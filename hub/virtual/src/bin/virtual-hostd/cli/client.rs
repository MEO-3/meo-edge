use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

pub async fn send(socket_path: &str, command: &str) -> hub::Result<()> {
    let mut stream = UnixStream::connect(socket_path)
        .await
        .map_err(|e| format!("cannot reach virtual-hostd: {e}"))?;
    stream.write_all(command.as_bytes()).await?;
    stream.shutdown().await?;

    let mut reply = String::new();
    stream.read_to_string(&mut reply).await?;
    print!("{reply}");
    Ok(())
}
