use enzui_widgets::about_dialog::AppAbout;

pub(crate) const INFO: AppAbout = AppAbout {
    name: "Terminal",
    icon: include_bytes!("../assets/dev.enzim.Terminal.svg"),
    description: "Run local shells and connect to remote hosts.",
    version: env!("CARGO_PKG_VERSION"),
    license: env!("CARGO_PKG_LICENSE"),
    repository: env!("CARGO_PKG_REPOSITORY"),
};
