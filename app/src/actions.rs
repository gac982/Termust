use gtk::prelude::*;
use gtk4 as gtk;
use termust_agents::AgentStatus;

pub(crate) fn update_agent_bar(
    bar: &gtk::Box,
    icon: &gtk::Image,
    name: &gtk::Label,
    task: &gtk::Label,
    dot: &gtk::Label,
    agent: Option<&AgentStatus>,
) {
    let Some(agent) = agent else {
        bar.set_visible(false);
        return;
    };
    bar.set_visible(true);
    icon.set_icon_name(Some(&agent.icon));
    if icon.icon_name().is_none() {
        icon.set_icon_name(Some("avatar-default-symbolic"));
    }
    name.set_text(&agent.display_name);
    task.set_text(&agent.task);
    task.set_tooltip_text(Some(&agent.task));
    dot.set_tooltip_text(Some(&agent.state.label()));
    dot.set_css_classes(&["termust-agent-dot", agent.state.css_class()]);
}
