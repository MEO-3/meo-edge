use std::net::SocketAddr;

use rmqtt::context::ServerContext;
use rmqtt::net::Builder;
use rmqtt::server::MqttServer;

use super::auth::Auth;
use super::conf::MqttConf;

pub struct Broker {
    server: MqttServer,
}

impl Broker {
    pub async fn bind(
        tcp_addr: SocketAddr,
        ws_addr: SocketAddr,
        conf: MqttConf,
    ) -> hub::Result<Self> {
        let context = ServerContext::new().build().await;
        let hooks = context.extends.hook_mgr().register();
        Auth::new(conf).register(&*hooks).await;

        let external_tcp_listener = Builder::new()
            .name("external/tcp")
            .laddr(tcp_addr)
            .allow_anonymous(false)
            .reuseaddr(Some(true))
            .bind()?
            .tcp()?;
        let external_ws_listener = Builder::new()
            .name("external/ws")
            .laddr(ws_addr)
            .allow_anonymous(false)
            .reuseaddr(Some(true))
            .bind()?
            .ws()?;
        let server = MqttServer::new(context)
            .listener(external_tcp_listener)
            .listener(external_ws_listener)
            .build();
        Ok(Self { server })
    }

    pub async fn run(self) -> hub::Result<()> {
        self.server.run().await?;
        Ok(())
    }
}
