mod controller;
mod crd;
mod pipeline;

use kube::{Client, CustomResourceExt};
use tracing_subscriber::{fmt, EnvFilter};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("crd") {
        print!(
            "{}",
            serde_yaml::to_string(&crd::InterviewProcessing::crd())?
        );
        return Ok(());
    }

    fmt()
        .json()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    // In the cluster: the ServiceAccount token. On a laptop: ~/.kube/config / KUBECONFIG.
    let client = Client::try_default().await?;
    let namespace =
        std::env::var("WATCH_NAMESPACE").unwrap_or_else(|_| client.default_namespace().to_string());
    controller::run(client, &namespace).await;
    Ok(())
}
