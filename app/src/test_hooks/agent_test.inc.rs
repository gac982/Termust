#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_AGENT_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    let agent_bar = agent_bar.clone();
    let agent_icon = agent_icon.clone();
    let agent_name = agent_name.clone();
    let agent_task = agent_task.clone();
    let agent_dot = agent_dot.clone();
    let step = Rc::new(Cell::new(0usize));
    let mut failed = false;
    glib::timeout_add_local(Duration::from_millis(700), move || {
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-agent-test: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        let current = step.get();
        step.set(current + 1);
        match current {
            0 => {
                manager
                    .borrow()
                    .send_active(b"printf '\\033]0;opencode\\007'; exec sleep 30\n");
            }
            1 => {
                let agent = manager.borrow().active_agent();
                check(
                    "detecta opencode",
                    agent.as_ref().map(|agent| agent.id.as_str()) == Some("opencode"),
                );
                check(
                    "activo al recibir output",
                    agent
                        .as_ref()
                        .map(|agent| agent.state == AgentState::Active)
                        .unwrap_or(false),
                );
                check("barra visible", agent_bar.is_visible());
            }
            2..=5 => {}
            6 => {
                let agent = manager.borrow().active_agent();
                check(
                    "silencio pasa a Idle",
                    agent
                        .as_ref()
                        .map(|agent| agent.state == AgentState::Idle)
                        .unwrap_or(false),
                );
                check(
                    "Idle no es verde",
                    agent
                        .as_ref()
                        .map(|agent| !agent.state.is_green())
                        .unwrap_or(false),
                );
                manager.borrow().send_active(&[3]);
            }
            7 => {
                let agent = manager.borrow().active_agent();
                check(
                    "terminado tras Ctrl+C",
                    agent
                        .as_ref()
                        .map(|agent| matches!(agent.state, AgentState::Exited { .. }))
                        .unwrap_or(true),
                );
                let injected = AgentStatus {
                    id: "antigravity".into(),
                    display_name: "Antigravity".into(),
                    icon: "avatar-default-symbolic".into(),
                    task: "Antigravity · /tmp/proyecto".into(),
                    state: AgentState::WaitingInput,
                };
                update_agent_bar(
                    &agent_bar,
                    &agent_icon,
                    &agent_name,
                    &agent_task,
                    &agent_dot,
                    Some(&injected),
                );
                check(
                    "barra muestra Antigravity",
                    agent_name.text() == "Antigravity"
                        && agent_task.text().contains("Antigravity")
                        && agent_dot.has_css_class("termust-agent-waiting"),
                );
                eprintln!("termust-agent-test: {}", if failed { "FAIL" } else { "ok" });
                if failed {
                    std::process::exit(1);
                }
                app.quit();
                return glib::ControlFlow::Break;
            }
            _ => {}
        }
        glib::ControlFlow::Continue
    });
}
