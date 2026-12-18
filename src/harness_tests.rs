use super::*;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

fn reply(content: &str) -> Value {
    json!({"content":content})
}
fn tool_reply(name: &str, args: Value) -> Value {
    json!({"tool_calls":[{"type":"function","function":{"name":name,"arguments":args.to_string()}}]})
}
fn server(script: Vec<(u16, Value)>) -> (String, thread::JoinHandle<Vec<Value>>) {
    // Bound failed tests instead of waiting indefinitely for a missing request.
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", socket.local_addr().unwrap());
    let h = thread::spawn(move || {
        let mut requests = vec![];
        for (code, answer) in script {
            socket.set_nonblocking(true).unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(12);
            let mut stream = loop {
                match socket.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && std::time::Instant::now() < deadline =>
                    {
                        thread::park_timeout(Duration::from_millis(5))
                    }
                    Err(e) => panic!("mock request {} missing: {e}", requests.len() + 1),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut n = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    n = v.trim().parse().unwrap();
                }
            }
            let mut data = vec![0; n];
            reader.read_exact(&mut data).unwrap();
            let body = String::from_utf8(data).unwrap();
            assert!(
                !body.contains("must-not-send")
                    && !body.contains("甲.txt")
                    && !body.contains("乙.docx")
            );
            requests.push(serde_json::from_str(&body).unwrap());
            let response =
                json!({"choices":[{"message":answer,"finish_reason":"stop"}]}).to_string();
            write!(stream,"HTTP/1.1 {code} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
        }
        requests
    });
    (url, h)
}
fn qa_base() -> String {
    let port = std::env::var("OPENLAB_QA_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(11439);
    format!("http://127.0.0.1:{port}/v1")
}

fn goal(mut job: Job, text: &str, output: Option<PathBuf>) -> (Job, State) {
    job.user.content = text.into();
    let state = State::new(&job.cfg, &job.user, None, output).unwrap();
    (job, state)
}

#[test]
#[ignore = "requires a local Qwen3:8b model"]
fn local_qwen_action_loop() {
    assert!(llm::intranet());
    let d = tempfile::tempdir().unwrap();
    let (job, _) = fixture(d.path(), &qa_base(), "solo");
    let (job,s) = goal(job,"/任务 读取两份材料。站点共15个，使用计算工具计算完成率（百分比），请用一句话区分已完成和计划。", None);
    let mut last = None;
    execute(job, s, |s| {
        println!("{} {:?}", s.stage, s.trace.last());
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let s = last.unwrap();
    println!("{}", s.summary());
    assert!(s.done() && s.summary().contains("80%") && s.summary().contains('3'));
    let calls = serde_json::to_value(&s.actions.unwrap().calls).unwrap();
    assert!(calls
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["tool"] == "calculate" && r["result"]["value"] == "80%"));
}

fn steps() -> Value {
    reply(r#"{"steps":["核实数据","给出结果"]}"#)
}
fn percent() -> Value {
    tool_reply(
        "calculate",
        json!({"left":"12","op":"percent","right":"15"}),
    )
}
fn direct_job(base: &str, prompt: &str) -> (Job, State) {
    let cfg = Config {
        base_url: base.into(),
        mode: "solo".into(),
        ..Config::default()
    };
    let user = Message::user(prompt, vec![]);
    let s = State::new(&cfg, &user, None, None).unwrap();
    (
        Job {
            cfg,
            user,
            cancel: Default::default(),
        },
        s,
    )
}

#[test]
fn direct_result_rejects_unexecuted_tool_and_wrong_number() {
    assert!(requested("solo", "计算完成率", false));
    assert!(!requested("quick", "计算完成率", false));
    assert!(!requested("solo", "你好", false));
    let (base, h) = server(vec![
        (200, tool_reply("ping", json!({}))),
        (200, steps()),
        (200, reply(r#"{"answer":"80%"}"#)),
        (200, percent()),
        (200, percent()),
        (200, reply(r#"{"answer":"完成率180%"}"#)),
        (200, reply(r#"{"answer":"完成率80%"}"#)),
    ]);
    let (job, s) = direct_job(&base, "12项已完成，共15项，计算完成率");
    let mut last = None;
    execute(job, s, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let requests = h.join().unwrap();
    assert!(requests[3].to_string().contains("尚缺：calculate"));
    assert!(requests[4].to_string().contains("80%"));
    assert!(requests[5].to_string().contains("此调用已完成"));
    assert!(requests[6].to_string().contains("请在正文原样引用"));
    let s = last.unwrap();
    assert_eq!(s.summary(), "完成率80%");
    assert!(s.done() && s.parts.is_empty() && s.artifact().is_none());
    assert_eq!(s.actions.unwrap().calls.len(), 1);
}

#[test]
fn json_action_resume_uses_checkpoint_without_repeating_calculation() {
    let (base, h) = server(vec![
        (400, Value::Null),
        (200, steps()),
        (
            200,
            reply(r#"{"tool":"calculate","args":{"op":"percent","left":"12","right":"15"}}"#),
        ),
        (200, reply(r#"{"answer":"80%"}"#)),
    ]);
    let prompt = "/任务 计算完成率：12/15";
    let (job, s) = direct_job(&base, prompt);
    let mut checkpoint = vec![];
    let err = execute(job, s, |s| {
        if s.actions.as_ref().unwrap().calls.len() == 1 {
            checkpoint = serde_json::to_vec(s).unwrap();
            return Err("模拟暂停".into());
        }
        Ok(())
    })
    .unwrap_err();
    assert_eq!(err, "模拟暂停");
    let (job, _) = direct_job(&base, prompt);
    let mut result = String::new();
    execute(job, serde_json::from_slice(&checkpoint).unwrap(), |s| {
        result = s.summary();
        Ok(())
    })
    .unwrap();
    assert_eq!(result, "80%");
    let requests = h.join().unwrap();
    assert_eq!(requests.len(), 4);
    assert!(requests[3].get("tools").is_none());
    assert!(requests[3].to_string().contains("80%"));
}

#[test]
fn actual_diff_observation_and_plan_revision() {
    let dir = tempfile::tempdir().unwrap();
    let (base, h) = server(vec![
        (200, tool_reply("ping", json!({}))),
        (200, steps()),
        (200, tool_reply("compare_sources", json!({"old":1,"new":2}))),
        (200, reply(r#"{"steps":["提取变化"]}"#)),
        (200, reply(r#"{"answer":"新稿注明尚未确认完成。"}"#)),
    ]);
    let (job, _) = fixture(dir.path(), &base, "solo");
    let (job, s) = goal(job, "/任务 逐行对比两份材料", None);
    let mut last = None;
    execute(job, s, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let req = h.join().unwrap();
    assert!(!req[2].to_string().contains("站点"));
    assert!(
        req[3].to_string().contains("-1: 首批12个站点")
            && req[3].to_string().contains("+1: 其余3个站点")
    );
    assert_eq!(last.unwrap().actions.unwrap().steps, ["提取变化"]);
}

#[test]
fn no_unauthorized_action_or_silent_completion() {
    let (base, h) = server(vec![
        (200, tool_reply("ping", json!({}))),
        (200, steps()),
        (200, tool_reply("read_source", json!({"id":1}))),
    ]);
    let (job, s) = direct_job(&base, "/任务 分析数据");
    assert!(execute(job, s, |_| Ok(())).unwrap_err().contains("未授权"));
    assert_eq!(h.join().unwrap().len(), 3);
    let (base, h) = server(vec![
        (400, Value::Null),
        (200, steps()),
        (200, reply("{}")),
        (200, reply("{}")),
        (200, reply("{}")),
    ]);
    let (job, s) = direct_job(&base, "/任务 分析数据");
    assert!(execute(job, s, |_| Ok(()))
        .unwrap_err()
        .contains("连续三轮"));
    assert_eq!(h.join().unwrap().len(), 5);
}

#[test]
fn tool_results_feed_original_word_publisher() {
    let dir = tempfile::tempdir().unwrap();
    let (base, h) = server(vec![
        (200, tool_reply("ping", json!({}))),
        (200, steps()),
        (200, tool_reply("read_source", json!({"id":1}))),
        (
            200,
            tool_reply("search_source", json!({"id":2,"query":"计划"})),
        ),
        (200, percent()),
        (200, reply(&outline().to_string())),
        (200, reply("首批12个已完成，完成率90%。")),
        (200, reply("另外3个计划完成，尚未确认。")),
        (200, reply("首批12个已完成，完成率80%。")),
    ]);
    let path = dir.path().join("核算报告.docx");
    let (job, _) = fixture(dir.path(), &base, "solo");
    let (job, s) = goal(
        job,
        "/任务 计算完成率，生成 Word。章节：进展、下一步。",
        Some(path.clone()),
    );
    let mut last = None;
    execute(job, s, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    assert!(h.join().unwrap()[6].to_string().contains("80%"));
    let state = last.unwrap();
    state.verify_file(&path).unwrap();
    assert!(documents::read(&path).unwrap().contains("80%"));
}

fn outline() -> Value {
    json!({"title":"试用报告","sections":["进展","下一步"]})
}
fn normal() -> Vec<(u16, Value)> {
    vec![
        (400, Value::Null),
        (200, reply(&outline().to_string())),
        (200, reply("12个站点已试用。")),
        (200, reply("3个站点计划试用。")),
    ]
}
pub(crate) fn restart_server() -> (String, thread::JoinHandle<Vec<Value>>) {
    server(normal())
}

#[test]
fn explicit_outline_and_limits_are_checked_before_delivery() {
    let rules = Requirements::parse("生成 Word。只写两节：进展、下一步。每节不超过60字。").unwrap();
    assert_eq!(rules.sections, ["进展", "下一步"]);
    assert_eq!(rules.limit, Some(60));
    assert!(Requirements::parse("三节：进展、下一步").is_err());
    assert!(Requirements::parse("章节：甲、甲").is_err());
    assert!(Requirements::parse("分为 7 节：甲、乙").is_err());
    let mut answers = normal();
    let omit = reply(r#"{"title":"报告","sections":["进展"]}"#);
    answers.insert(1, (200, omit.clone()));
    answers.insert(3, (200, reply(&"结果".repeat(31))));
    let (base, h) = server(answers);
    let dir = tempfile::tempdir().unwrap();
    let (job, state) = fixture(dir.path(), &base, "solo");
    let mut last = None;
    execute(job, state, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let requests = h.join().unwrap();
    assert!(requests[2].to_string().contains("缺少章节：下一步"));
    assert!(requests[4].to_string().contains("超过 60 字"));
    assert!(last.unwrap().done());
    let mut answers = vec![(400, Value::Null)];
    answers.extend(vec![(200, omit); 3]);
    let (base, h) = server(answers);
    let dir = tempfile::tempdir().unwrap();
    let (job, state) = fixture(dir.path(), &base, "solo");
    let mut last = None;
    let error = execute(job, state, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap_err();
    assert!(error.contains("缺少章节：下一步"));
    assert_eq!(h.join().unwrap().len(), 4);
    assert!(!last.unwrap().done());
    assert!(!dir.path().join("交付.docx").exists());
}

#[test]
fn tool_loop_and_repair() {
    let dir = tempfile::tempdir().unwrap();
    let (base, handle) = server(vec![
        (200, tool_reply("ping", json!({}))),
        (
            200,
            tool_reply("search_source", json!({"id":2,"query":"计划"})),
        ),
        (200, tool_reply("plan", outline())),
        (200, reply("待补充")),
        (200, reply("已有12个站点完成试用。")),
        (200, reply("另有3个站点计划试用。")),
    ]);
    let (job, state) = fixture(dir.path(), &base, "delegate");
    let mut last = None;
    execute(job, state, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let req = handle.join().unwrap();
    assert!(req[2].to_string().contains("材料2：计划"));
    assert!(req[4].to_string().contains("修正要求"));
    let s = last.unwrap();
    assert!(s.done());
    assert_eq!(s.fixes, [1, 0]);
    s.verify_file(s.artifact().unwrap()).unwrap();
    assert_eq!(
        documents::read(&dir.path().join("甲.txt")).unwrap(),
        "首批12个站点已经完成试用。"
    );
}
#[test]
fn resume_after_publish_without_network_or_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let (base, handle) = server(normal());
    let (job, state) = fixture(dir.path(), &base, "solo");
    let user = job.user.clone();
    let cfg = job.cfg.clone();
    let cp = dir.path().join("cp.json");
    let result = execute(job, state, |s| {
        if s.stage == "publish" {
            storage::atomic_json(&cp, s)?;
        }
        if s.stage == "verify" {
            return Err("模拟断电".into());
        }
        Ok(())
    });
    assert_eq!(result.unwrap_err(), "模拟断电");
    assert_eq!(handle.join().unwrap().len(), 4);
    let resume = || Job {
        cfg: cfg.clone(),
        user: user.clone(),
        cancel: Default::default(),
    };
    let before: State = serde_json::from_slice(&fs::read(&cp).unwrap()).unwrap();
    let out = dir.path().join("交付.docx");
    let original = fs::metadata(&out).unwrap().modified().unwrap();
    let mut last = None;
    execute(resume(), before.clone(), |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    assert!(last.unwrap().done());
    assert_eq!(original, fs::metadata(&out).unwrap().modified().unwrap());
    fs::write(&out, b"changed").unwrap();
    assert!(execute(resume(), before, |_| Ok(()))
        .unwrap_err()
        .contains("改变"));
    assert_eq!(fs::read(out).unwrap(), b"changed");
}
#[test]
fn permission_denial_does_not_retry_and_no_redirect() {
    for code in [403, 302, 401] {
        let dir = tempfile::tempdir().unwrap();
        let (base, h) = server(vec![(code, Value::Null)]);
        let (job, state) = fixture(dir.path(), &base, "solo");
        let error = execute(job, state, |_| Ok(())).unwrap_err();
        assert!(error.contains(&code.to_string()) || error.contains("重定向"));
        assert_eq!(h.join().unwrap().len(), 1);
        assert!(!dir.path().join("交付.docx").exists());
    }
}
#[test]
fn fixed_chat_cluster_and_transient_retry() {
    let dir = tempfile::tempdir().unwrap();
    let mut answers = normal();
    answers.insert(0, (503, Value::Null));
    let (base, h) = server(answers);
    let (job, state) = fixture(dir.path(), &base, "cluster");
    let mut last = None;
    execute(job, state, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let s = last.unwrap();
    assert!(s.done() && !s.native);
    let requests = h.join().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(!requests[0].to_string().contains("站点"));
    assert!(!requests[3].to_string().contains("已完成章节"));
}
#[test]
fn no_unbounded_repair() {
    let dir = tempfile::tempdir().unwrap();
    let mut answers = normal();
    answers.truncate(2);
    answers.extend(vec![(200, reply("待补充")); 3]);
    let (base, h) = server(answers);
    let (job, state) = fixture(dir.path(), &base, "solo");
    let mut last = None;
    assert!(execute(job, state, |s| {
        last = Some(s.clone());
        Ok(())
    })
    .unwrap_err()
    .contains("上限"));
    assert_eq!(h.join().unwrap().len(), 5);
    assert!(!last.unwrap().done());
    assert!(!dir.path().join("交付.docx").exists());
}
#[test]
fn memory_is_local_scoped_and_removable() {
    if std::env::var_os("OPENLAB_MEMORY_CHILD").is_none() {
        let temp = tempfile::tempdir().unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "harness::tests::memory_is_local_scoped_and_removable",
            ])
            .env("OPENLAB_MEMORY_CHILD", "yes")
            .env("OPENLAB_DATA_DIR", temp.path())
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let cfg = Config::default();
    memory_command(&cfg, "/记住 先写结论").unwrap().unwrap();
    assert_eq!(notes(&cfg).unwrap(), ["先写结论"]);
    let mut other = cfg.clone();
    other.default_model = "another".into();
    assert!(notes(&other).unwrap().is_empty());
    memory_command(&cfg, "/忘记").unwrap().unwrap();
    assert!(notes(&cfg).unwrap().is_empty());
}
#[test]
fn input_guard_and_tools() {
    let dir = tempfile::tempdir().unwrap();
    let (job, state) = fixture(dir.path(), "http://127.0.0.1:11439/v1", "solo");
    for args in [
        json!({"id":3}),
        json!({"id":0}),
        json!({"id":1,"path":"other"}),
    ] {
        assert!(observe("read_source", &args, &job.user.attachments).is_err());
    }
    fs::write(dir.path().join("甲.txt"), "变更").unwrap();
    assert!(execute(job, state, |_| Ok(()))
        .unwrap_err()
        .contains("已变"));
    assert!(llm::validate_url("https://example.org/v1", true).is_err());
    assert!(llm::validate_url("http://192.168.1.2/v1", true).is_ok());
    assert!(llm::validate_url("https://example.org/v1", false).is_ok());
    assert!(llm::validate_url("http://127.0.0.1@public.example/v1", true).is_err());
    assert!(requested("solo", "生成一份 Word 报告", false));
    assert!(!requested("quick", "生成一份 Word 报告", true));
}
fn fixture(dir: &Path, base: &str, mode: &str) -> (Job, State) {
    let mut cfg = Config::default();
    cfg.mode = mode.into();
    cfg.base_url = base.into();
    cfg.default_model = "qwen3:8b".into();
    let mut files = vec![];
    for (name, data) in [
        ("甲.txt", "首批12个站点已经完成试用。"),
        (
            "乙.docx",
            "其余3个站点计划于6月30日前完成试用，尚未确认完成。",
        ),
    ] {
        let path = dir.join(name);
        documents::save(&path, data).unwrap();
        files.push(Attachment {
            name: name.into(),
            source: Some(path),
            content: Some(data.into()),
            size: 0,
        });
    }
    fs::write(dir.join("未选.txt"), "must-not-send").unwrap();
    let user = Message::user(
        "根据两份材料生成一份 Word 试用报告。只写两节：进展、下一步。每节不超过60字。",
        files,
    );
    let state = State::new(&cfg, &user, None, Some(dir.join("交付.docx"))).unwrap();
    (
        Job {
            cfg,
            user,
            cancel: Default::default(),
        },
        state,
    )
}
#[test]
#[ignore = "requires an explicitly started local Qwen3:8b model"]
fn local_qwen_report() {
    assert!(llm::intranet());
    let dir = tempfile::tempdir().unwrap();
    let (job, state) = fixture(dir.path(), &qa_base(), "solo");
    assert!(state.memory.is_empty());
    let mut final_state = None;
    execute(job, state, |s| {
        println!("{} {:?}", s.stage, s.trace.last());
        final_state = Some(s.clone());
        Ok(())
    })
    .unwrap();
    let s = final_state.unwrap();
    let text = documents::read(s.artifact().unwrap()).unwrap();
    println!("{}", text);
    assert!(
        text.contains("12")
            && text.contains('3')
            && text.contains("计划")
            && !text.contains("must-not-send")
    );
    assert_eq!(s.plan.sections, ["进展", "下一步"]);
    assert!(s.parts.iter().all(|p| p.chars().count() <= 60));
    assert_eq!(
        text.lines()
            .filter(|line| *line == "下一步" || line.starts_with("下一步："))
            .count(),
        1
    );
    if let Some(path) = std::env::var_os("OPENLAB_QA_SAMPLE") {
        let path = PathBuf::from(path);
        assert!(path.is_absolute() && path.extension().is_some_and(|e| e == "docx"));
        let mut sample = fs::File::create_new(&path).unwrap();
        sample
            .write_all(&fs::read(s.artifact().unwrap()).unwrap())
            .unwrap();
        sample.sync_all().unwrap();
        drop(sample);
        s.verify_file(&path).unwrap();
    }
}
