use uuid::Uuid;

#[tokio::main(flavor = "current_thread")]
async fn main() -> hub::Result<()> {
    let id: Uuid = std::env::args()
        .nth(1)
        .ok_or("usage: virtual-node <id>")?
        .parse()?;
    println!("node {id} started");

    // virtual-hostd holds the other end of stdin; it closes to stop the node, or when it dies.
    tokio::io::copy(&mut tokio::io::stdin(), &mut tokio::io::sink()).await?;
    println!("node {id} stopped");
    Ok(())
}
