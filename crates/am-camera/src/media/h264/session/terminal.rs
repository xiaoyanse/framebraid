//! 订阅终态读数：会话终态对订阅方带类型可见。
use super::{DenyReason, H264Subscription};

impl H264Subscription {
    /// 本订阅所属会话的终态原因；未终态与正常停流为 `None`。
    /// 终态先登记、后投递关闭消息——收到 `H264Message::Closed(1008, …)` 后读本方法必已非空。
    /// 仅 401 等价类计终态；403 不判终态按既有退避重试、本入口保持 `None`（403 计终态的开关在 C 接口 `auth_guard`）。
    /// 订阅建立前发生的认证终态不经本入口暴露：`subscribe()` 持续返回未就绪，每次订阅都会重新尝试（既有行为）。
    pub fn terminal(&self) -> Option<DenyReason> {
        self.core
            .terminal
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}
