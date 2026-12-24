use std::time::Duration;

use oneclient_auth::{AuthError, AuthResult, AuthService, MinecraftAccount};
use uuid::Uuid;

const SIGN_OUT_LEAVE_LIMIT: Duration = Duration::from_secs(10);

pub async fn leave_party_before_sign_out(auth: &AuthService, id: Uuid) {
    if auth
        .get_account(id)
        .await
        .is_some_and(|account| account.is_minecraft_token())
    {
        return;
    }

    let left = tokio::time::timeout(SIGN_OUT_LEAVE_LIMIT, async {
        let account = auth
            .account_for_launch(id)
            .await
            .map_err(|err| err.to_string())?;
        oneclient_polyplus::party::leave_for_sign_out(&account)
            .await
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|_| "timed out".to_string())
    .and_then(|left| left);

    if let Err(err) = left {
        tracing::warn!(%id, "could not leave the party before signing out: {err}");
    }
}

/// Select credentials for a game launch. Online features keep their usual auth path.
pub async fn for_game_launch(auth: &AuthService, id: Uuid) -> AuthResult<MinecraftAccount> {
    let mut saved = auth
        .get_account(id)
        .await
        .ok_or(AuthError::AccountNotFound(id))?;
    if saved.is_oneforall()
        && (saved.needs_sign_in()
            || saved.authlib_url() != Some(crate::game::oneforall::DEFAULT_AUTH_URL))
    {
        saved.access_token.clear();
        return Ok(saved);
    }
    if saved.is_oneforall() && !saved.is_expired() {
        return auth.validate_oneforall_for_game(saved).await;
    }
    match auth.account_for_launch(id).await {
        Err(AuthError::Custom(_)) if saved.is_oneforall() => {
            saved.access_token.clear();
            Ok(saved)
        }
        result => result,
    }
}
