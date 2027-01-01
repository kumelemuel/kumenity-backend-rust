use std::fmt;

/// Cómo se cifra la conexión con el servidor SMTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTls {
    /// Sin cifrar: solo para un servidor local de desarrollo (Mailpit).
    None,
    /// Conexión en claro que pasa a TLS con `STARTTLS` (típico en el 587).
    StartTls,
    /// TLS desde el primer byte (típico en el 465).
    Tls,
}

/// Usuario y contraseña del servidor SMTP. `Debug` está escrito a mano para
/// no mostrar la contraseña (ERR-4).
#[derive(Clone)]
pub struct SmtpCredentials {
    pub username: String,
    pub password: String,
}

impl fmt::Debug for SmtpCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpCredentials")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// Lo que necesita `SmtpVerificationCodeDeliveryAdapter`. Lo arma el
/// composition root a partir de las variables de entorno.
#[derive(Debug, Clone)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    /// Remitente de los mensajes, como `Kumenity <no-reply@example.com>`.
    pub from: String,
    /// `None`: el servidor no pide autenticación.
    pub credentials: Option<SmtpCredentials>,
    pub tls: SmtpTls,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ERR-4: la contraseña no sale en un `Debug`, tampoco en el de los
    /// settings que la contienen.
    #[test]
    fn debug_does_not_show_the_password() {
        let settings = SmtpSettings {
            host: "smtp.example.com".into(),
            port: 587,
            from: "no-reply@example.com".into(),
            credentials: Some(SmtpCredentials {
                username: "mailer".into(),
                password: "s3cret-smtp-password".into(),
            }),
            tls: SmtpTls::StartTls,
        };

        let shown = format!("{settings:?}");

        assert!(!shown.contains("s3cret-smtp-password"), "{shown}");
        assert!(shown.contains("mailer"), "{shown}");
    }
}
