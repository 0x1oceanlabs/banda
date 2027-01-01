//! A device that asks to be paired: its `ask` proved and kept, then
//! answered with the Person's word, and the network it brings read in
//! time (#2771).

use super::{
    Asked, Asking, Came, DeviceFrame, Door, DoorFrame, Place, ask_message, code, fits, left,
    paired_message, revoked,
};
use crate::{Code, Refusal, api};
use axum::extract::ws::WebSocket;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::StreamExt;
use ring::signature::{ED25519, UnparsedPublicKey};
use std::sync::Arc;

/// How long a name a device asks by may be, in characters.
const NAME_MOST: usize = 64;

/// A device's `ask` on a connection the door gave `door_nonce`, from a
/// page of `origin`: the asking the engine is to keep, with its code; or
/// why not, as where it does not prove the key it names.
fn asking(
    door: &Door,
    door_nonce: &str,
    origin: Option<String>,
    asks: DeviceFrame,
) -> Result<(Asking, String), Refusal> {
    let invalid = || {
        Refusal::invalid(
            "A device asks by its Ed25519 key, a name of 1 to 64 characters on one line, \
             and its kind in one word.",
        )
    };
    let DeviceFrame::Ask {
        key: said,
        name,
        kind,
        sig,
        invited,
        network: _,
    } = asks
    else {
        return Err(invalid());
    };
    // As it was sent and signed: no space around it, and nothing that
    // draws as something else beside the Person's Allow.
    let named = !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= NAME_MOST
        && !name.chars().any(hidden);
    // An origin is a scheme and a host: one longer than a name is none.
    if origin.as_deref().is_some_and(|origin| !fits(origin)) {
        return Err(invalid());
    }
    let key: [u8; 32] = (URL_SAFE_NO_PAD.decode(&said).ok())
        .and_then(|key| key.try_into().ok())
        .ok_or_else(invalid)?;
    // What kinds there are is the engine's to say ([`Devices::ask`]).
    if !named || !fits(&kind) {
        return Err(invalid());
    }
    // It holds the key it names, here and now: none asks in another's.
    let message = ask_message(
        door_nonce,
        &door.host_key,
        origin.as_deref().unwrap_or_default(),
        &said,
        &kind,
        &name,
    );
    let sig = URL_SAFE_NO_PAD.decode(sig).map_err(|_| invalid())?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(message.as_bytes(), &sig)
        .map_err(|_| invalid())?;
    let code = code(&key, door_nonce);
    let asking = Asking {
        key,
        name,
        kind,
        origin,
        code,
        nonce: door_nonce.to_owned(),
        invited,
    };
    Ok((asking, said))
}

/// Whether `letter` does not show as itself in a name: a control, a mark
/// that turns the text's direction, or one of no width.
fn hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// Answers a device's `ask`: `asked` with its code, then the Person's
/// word as it comes, `paired` or `goodbye`; `goodbye` too as its time is
/// out. A device that goes meanwhile is forgotten. One the port takes the
/// network of, which it said it brings, is asked for it with `asked`, and
/// may send it, under what its `place` lets it, within the time of a first
/// frame (#2771).
pub(super) async fn asked(
    door: &Arc<Door>,
    door_nonce: &str,
    origin: Option<String>,
    asks: DeviceFrame,
    place: Place,
    mut sink: futures::stream::SplitSink<WebSocket, axum::extract::ws::Message>,
    stream: futures::stream::SplitStream<WebSocket>,
) {
    let refuse = |reason| api::Farewell { reason, sig: None };
    let brings = matches!(asks, DeviceFrame::Ask { network: true, .. });
    let kept = asking(door, door_nonce, origin, asks)
        .and_then(|(asking, key)| Ok((asking.code.clone(), key, door.devices.ask(asking)?)));
    let (
        code,
        key,
        Asked {
            until,
            mut answer,
            network,
        },
    ) = match kept {
        Ok(kept) => kept,
        Err(reason) => return api::refuse(sink, refuse(reason)).await,
    };
    let knock = place.asking();
    let network = match network {
        Some(network) if !brings => {
            let _ = network.send(None);
            None
        }
        network => network,
    };
    if network.is_some()
        && let Some(knock) = &knock
    {
        knock.brings_network();
    }
    let said = DoorFrame::Asked {
        code: code.clone(),
        until,
        network: network.is_some(),
    };
    let asked = api::sent(&mut sink, api::text(&said)).await;
    let left = left(until);
    // It says nothing more while it waits, but the network it was asked
    // for and what keeps a connection alive: gone, deaf to `asked`, or
    // saying more, its asking goes with it. A network that did not come
    // whole and in time is let go of unsent, and the port says why it lets
    // no one in.
    let gone = async {
        use axum::extract::ws::Message;
        if !asked {
            return;
        }
        let mut said = stream.filter(|next| {
            let alive = matches!(next, Ok(Message::Ping(_) | Message::Pong(_)));
            std::future::ready(!alive)
        });
        if let Some(network) = network {
            match tokio::time::timeout(api::HELLO_WITHIN, said.next()).await {
                Ok(Some(Ok(Message::Text(text)))) => {
                    if let Ok(DeviceFrame::Network { brought }) = serde_json::from_str(&text) {
                        let _ = network.send(Some(brought));
                    }
                }
                Ok(_) => return,
                Err(_) => {}
            }
        }
        said.next().await;
    };
    let answered = tokio::select! {
        // An answer that came as its time ran out counts.
        biased;
        answer = &mut answer => match answer {
            Ok(Ok(device)) => Ok(device),
            Ok(Err(reason)) => Err(Some(reason)),
            Err(_) => Err(Some(Refusal::new(Code::Expired,
                "This device asks no more here: it asked again, or its time ran out.",
            ))),
        },
        () = tokio::time::sleep(left) => {
            Err(Some(Refusal::new(Code::Expired, "Nobody allowed this device in time. Ask again.")))
        }
        () = gone => Err(None),
    };
    // Its asking ends here. One let in as it did is in, so the member it
    // brings is taken in too: it comes back by its key.
    answer.close();
    let answered = answered.or_else(|reason| match answer.try_recv() {
        Ok(Ok(came)) => Ok(came),
        _ => Err(reason),
    });
    // The member it brings is one before it hears it is paired; a device
    // whose invitation is not admitted is let go of.
    let answered = match answered {
        Ok(Came {
            device,
            by: Some(by),
            member,
        }) => match (door.kernel.members)
            .admit(door.kernel.machine.as_deref(), by, member)
            .await
        {
            Ok(()) => Ok(device),
            Err(refused) => {
                // Its files are written off the async workers.
                let door = door.clone();
                let _ = tokio::task::spawn_blocking(move || door.devices.unpaired(device)).await;
                Err(Some(refused))
            }
        },
        answered => answered.map(|came| came.device),
    };
    // It hears it is paired only as it is, once the roads let it in: it may
    // be removed meanwhile, or the port did not keep it.
    let answered = match answered {
        Ok(device) => {
            door.devices.reaches(device).await;
            let now = door.devices.device(door.devices.stands_for(device));
            match now.map(|one| one.removed) {
                Some(false) => Ok(device),
                Some(true) => Err(Some(revoked())),
                None => Err(Some(Refusal::new(
                    Code::Busy,
                    "Banda couldn’t save this device. Try connecting again in a moment.",
                ))),
            }
        }
        refused => refused,
    };
    match answered {
        Ok(device) => {
            let said = paired_message(door_nonce, &key, device);
            let sig = URL_SAFE_NO_PAD.encode(door.devices.sign(said.as_bytes()));
            api::last(sink, api::text(&DoorFrame::Paired { device, sig })).await;
        }
        Err(reason) => {
            // Its answer is let go of by now: the engine forgets it.
            door.devices.left(&code);
            if let Some(reason) = reason {
                api::refuse(sink, refuse(reason)).await;
            }
        }
    }
}
