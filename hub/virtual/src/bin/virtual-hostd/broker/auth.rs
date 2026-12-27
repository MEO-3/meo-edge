use async_trait::async_trait;
use rmqtt::codec::v5::SubscribeAckReason;
use rmqtt::hook::{Handler, HookResult, Parameter, Register, ReturnType, Type};
use rmqtt::types::{AuthResult, ConnectInfo, LastWill, PublishAclResult, SubscribeAclResult};
use uuid::Uuid;

use super::conf::MqttConf;

#[derive(Clone)]
pub struct Auth {
    conf: MqttConf,
}

impl Auth {
    pub fn new(conf: MqttConf) -> Self {
        Self { conf }
    }

    pub async fn register(self, hooks: &dyn Register) {
        for event in [
            Type::ClientAuthenticate,
            Type::ClientSubscribeCheckAcl,
            Type::MessagePublishCheckAcl,
        ] {
            hooks.add(event, Box::new(self.clone())).await;
        }
        hooks.start().await;
    }

    fn login(&self, client: &ConnectInfo) -> AuthResult {
        let username = client.username().map(|name| &**name);
        let password = client.password().map(|password| &**password);
        if username != Some(self.conf.username.as_str())
            || password != Some(self.conf.password.as_bytes())
        {
            return AuthResult::BadUsernameOrPassword;
        }
        if !is_proxy_id(client.client_id()) {
            return AuthResult::NotAuthorized;
        }
        let will_topic = match client.last_will() {
            Some(LastWill::V3(will)) => Some(&will.topic),
            Some(LastWill::V5(will)) => Some(&will.topic),
            None => None,
        };
        if will_topic.is_some_and(|topic| !is_own_topic(client.client_id(), topic)) {
            return AuthResult::NotAuthorized;
        }
        AuthResult::Allow(false, None)
    }
}

#[async_trait]
impl Handler for Auth {
    async fn hook(&self, param: &Parameter, acc: Option<HookResult>) -> ReturnType {
        let result = match param {
            Parameter::ClientAuthenticate(client) => HookResult::AuthResult(self.login(client)),
            Parameter::ClientSubscribeCheckAcl(session, subscribe) => {
                let allowed = is_own_topic(&session.id.client_id, &subscribe.topic_filter);
                HookResult::SubscribeAclResult(if allowed {
                    SubscribeAclResult::new_success(subscribe.opts.qos(), None)
                } else {
                    SubscribeAclResult::new_failure(SubscribeAckReason::NotAuthorized)
                })
            }
            Parameter::MessagePublishCheckAcl(session, publish) => {
                let allowed = is_own_topic(&session.id.client_id, &publish.topic);
                HookResult::PublishAclResult(if allowed {
                    PublishAclResult::allow()
                } else {
                    PublishAclResult::rejected(true, None)
                })
            }
            _ => return (true, acc),
        };
        (false, Some(result))
    }
}

fn is_proxy_id(client_id: &str) -> bool {
    Uuid::parse_str(client_id).is_ok_and(|id| id.to_string() == client_id)
}

fn is_own_topic(proxy_id: &str, topic: &str) -> bool {
    topic.starts_with(&format!("meo/v1/proxy/{proxy_id}/"))
}
