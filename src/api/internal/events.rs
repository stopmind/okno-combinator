use crate::{api::ApiCtx, db::Submission, service::users::Notification};
use axum::{
    extract::{State, WebSocketUpgrade, ws::WebSocket},
    response::Response,
};
use log::error;
use serde::Serialize;
use tokio::select;

#[derive(Serialize)]
enum Event {
    Notification(Notification),
    Submit(Submission),
}

pub async fn websocket(State(ctx): State<ApiCtx>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|mut socket| async move {
        let mut notifications = ctx.users.get_notifications_receiver();
        let mut new_submissions = ctx.subs.get_new_submissions_receiver();

        loop {
            let result = select! {
                Ok(notification) = notifications.recv() => {
                    send_event(&mut socket, Event::Notification(notification))
                },
                Ok(submission) = new_submissions.recv() => {
                    send_event(&mut socket, Event::Submit(submission))
                }
            }
            .await;

            if let Err(err) = result {
                error!("internal events websocket error: {err}");
            }
        }
    })
}

async fn send_event(socket: &mut WebSocket, event: Event) -> anyhow::Result<()> {
    socket.send(serde_json::to_string(&event)?.into()).await?;
    Ok(())
}
