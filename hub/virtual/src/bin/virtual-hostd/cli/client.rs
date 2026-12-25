use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

/// Sends a command to the daemon and prints the reply.
pub async fn send(socket_path: &str, command: &str) -> hub::Result<()> {
    let mut stream = UnixStream::connect(socket_path)
        .await
        .map_err(|e| format!("cannot reach virtual-hostd: {e}"))?;
    stream.write_all(command.as_bytes()).await?;
    // Tell the daemon that no more commands follow.
    stream.shutdown().await?;

    let mut reply = String::new();
    stream.read_to_string(&mut reply).await?;
    print!("{reply}");
    Ok(())
}
