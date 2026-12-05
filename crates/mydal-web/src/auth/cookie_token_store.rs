use std::time::Duration;

use topcoat::context::Cx;
use topcoat::cookie::{Cookie, Cookies, SameSite, cookies};
use topcoat::session::{Token, TokenStore, TokenStoreFuture};

const PLAIN_HTTP_COOKIE_NAME: &str = "mydal_session";
const SECURE_HOST_COOKIE_NAME: &str = "mydal_session";

/// Cookie-backed [`TokenStore`] whose `Secure` attribute and `__Host-` prefix
/// adapt to `MYDAL_WEB_COOKIE_SECURE` so both plain HTTP Docker setups and
/// HTTPS reverse-proxy deployments work cleanly.
#[derive(Debug, Clone, Copy)]
pub struct AppCookieTokenStore {
    secure: bool,
}

impl AppCookieTokenStore {
    /// Creates a cookie token store with the given `secure` flag.
    #[must_use]
    pub const fn new(secure: bool) -> Self {
        Self { secure }
    }

    fn cookie_name(&self) -> &'static str {
        if self.secure {
            SECURE_HOST_COOKIE_NAME
        } else {
            PLAIN_HTTP_COOKIE_NAME
        }
    }
}

impl TokenStore for AppCookieTokenStore {
    fn read<'a>(&'a self, cx: &'a Cx) -> TokenStoreFuture<'a, Option<Token>> {
        Box::pin(async move {
            let cookie = if self.secure {
                cookies(cx).override_prefix_host().get(self.cookie_name())
            } else {
                cookies(cx).get(self.cookie_name())
            };
            let Some(cookie) = cookie else {
                return Ok(None);
            };
            Ok(Token::decode(cookie.value_trimmed()).ok())
        })
    }

    fn write<'a>(
        &'a self,
        cx: &'a Cx,
        token: Token,
        max_age: Duration,
    ) -> TokenStoreFuture<'a, ()> {
        Box::pin(async move {
            let max_age = topcoat::cookie::time::Duration::try_from(max_age)?;
            let jar = cookies(cx)
                .override_same_site(SameSite::Lax)
                .override_http_only(true)
                .override_secure(self.secure)
                .override_path("/")
                .override_max_age(max_age);

            if self.secure {
                jar.override_prefix_host()
                    .add(Cookie::new(self.cookie_name(), token.encode()));
            } else {
                jar.add(Cookie::new(self.cookie_name(), token.encode()));
            }
            Ok(())
        })
    }

    fn delete<'a>(&'a self, cx: &'a Cx) -> TokenStoreFuture<'a, ()> {
        Box::pin(async move {
            let jar = cookies(cx)
                .override_same_site(SameSite::Lax)
                .override_http_only(true)
                .override_secure(self.secure)
                .override_path("/");

            if self.secure {
                jar.override_prefix_host()
                    .remove(Cookie::new(self.cookie_name(), ""));
            } else {
                jar.remove(Cookie::new(self.cookie_name(), ""));
            }
            Ok(())
        })
    }
}
