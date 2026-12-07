//! Polkit authorization verification over system D-Bus.

use std::collections::HashMap;
use std::time::Duration;
use zbus::Connection;
use zbus::zvariant::Value;

use crate::service::types::HardwareControlError;

/// Action ID defined in `data/polkit/com.zenomen.hardware.policy`.
pub const POLKIT_ACTION_CONTROL: &str = "com.zenomen.hardware.control";

/// Upper bound on a `CheckAuthorization` reply.
///
/// With `allow_user_interaction` set, polkit waits for an authentication agent
/// dialog. On a session without a working agent the reply never arrives, and an
/// unbounded wait wedges the privileged method (and the caller's D-Bus call)
/// forever. Bounded below the GUI's 30 s action timeout so the real error is
/// what the user sees.
const POLKIT_REPLY_TIMEOUT: Duration = Duration::from_secs(20);

/// Result from polkit `CheckAuthorization` call: (is_authorized, is_challenge, details).
#[derive(Debug, Clone)]
pub struct AuthorizationResult {
    pub is_authorized: bool,
    pub is_challenge: bool,
    pub details: HashMap<String, String>,
}

/// Polkit verifier communicating with `org.freedesktop.PolicyKit1.Authority`.
pub struct PolkitVerifier;

impl PolkitVerifier {
    /// Verify if `caller_bus_name` is authorized to perform `action_id`.
    ///
    /// If `allow_user_interaction` is true (flag = 1), polkit is allowed to trigger
    /// an authentication agent dialog (e.g., password prompt) for the active session.
    pub async fn check_authorization(
        connection: &Connection,
        caller_bus_name: &str,
        action_id: &str,
        allow_user_interaction: bool,
    ) -> Result<bool, HardwareControlError> {
        let mut subject_details: HashMap<&str, Value<'_>> = HashMap::new();
        subject_details.insert("name", Value::from(caller_bus_name));

        let subject = ("system-bus-name", subject_details);
        let action_details: HashMap<&str, &str> = HashMap::new();
        let flags: u32 = if allow_user_interaction { 1 } else { 0 };
        let cancellation_id = "";

        let call = async {
            let reply = connection
                .call_method(
                    Some("org.freedesktop.PolicyKit1"),
                    "/org/freedesktop/PolicyKit1/Authority",
                    Some("org.freedesktop.PolicyKit1.Authority"),
                    "CheckAuthorization",
                    &(subject, action_id, action_details, flags, cancellation_id),
                )
                .await;
            Some(reply)
        };

        let deadline = async {
            async_io::Timer::after(POLKIT_REPLY_TIMEOUT).await;
            None
        };

        let reply = futures_lite::future::or(call, deadline)
            .await
            .ok_or_else(|| {
                HardwareControlError::PolkitDenied(format!(
                    "PolicyKit did not answer within {}s; an authentication agent \
                     prompt was not answered",
                    POLKIT_REPLY_TIMEOUT.as_secs()
                ))
            })?
            .map_err(|e| {
                HardwareControlError::PolkitDenied(format!(
                    "Failed to query PolicyKit1 Authority: {e}"
                ))
            })?;

        let (is_authorized, _is_challenge, _details): (bool, bool, HashMap<String, String>) =
            reply.body().deserialize().map_err(|e| {
                HardwareControlError::PolkitDenied(format!(
                    "Invalid response body from PolicyKit1: {e}"
                ))
            })?;

        if is_authorized {
            Ok(true)
        } else {
            Err(HardwareControlError::PolkitDenied(format!(
                "Action '{action_id}' was not authorized for caller '{caller_bus_name}'"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_polkit_response_signature_matches_spec() {
        use zbus::zvariant::serialized::Context;
        use zbus::zvariant::to_bytes;

        let mut details = HashMap::new();
        details.insert(
            "polkit.message".to_string(),
            "Authentication required".to_string(),
        );

        let tuple: (bool, bool, HashMap<String, String>) = (true, false, details);
        let ctxt = Context::new_dbus(zbus::zvariant::Endian::Little, 0);
        let bytes = to_bytes(ctxt, &tuple).expect("serialization of (bba{ss}) should succeed");

        let (authorized, challenge, map): (bool, bool, HashMap<String, String>) = bytes
            .deserialize()
            .expect("deserialization of (bba{ss}) should succeed")
            .0;

        assert!(authorized);
        assert!(!challenge);
        assert_eq!(
            map.get("polkit.message").map(|s| s.as_str()),
            Some("Authentication required")
        );
    }
}
