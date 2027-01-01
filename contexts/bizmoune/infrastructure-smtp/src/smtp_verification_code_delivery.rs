use crate::{
    settings::{SmtpSettings, SmtpTls},
    smtp_fault::{fault, invalid},
};
use bizmoune_application::ports::outbound::verification_code_delivery_gateway::VerificationCodeDeliveryGateway;
use bizmoune_domain::model::account::{code_validation::CodeValidation, email::Email};
use kernel::{BoxFuture, Fault};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use std::time::Duration;

/// Cuánto espera cada operación con el servidor antes de rendirse.
const TIMEOUT: Duration = Duration::from_secs(10);

const SUBJECT: &str = "Tu código de verificación de Kumenity";

/// Adaptador de `VerificationCodeDeliveryGateway` sobre SMTP.
///
/// Sin `Debug`: el transporte guarda las credenciales. Construirlo no
/// conecta; cada entrega abre su conexión.
pub struct SmtpVerificationCodeDeliveryAdapter {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl SmtpVerificationCodeDeliveryAdapter {
    /// Arma el transporte. Un remitente que no es una dirección, o un host
    /// que no sirve para TLS, es un error de arranque: lo informa `main`.
    pub fn new(settings: &SmtpSettings) -> Result<Self, Fault> {
        let from = settings
            .from
            .parse::<Mailbox>()
            .map_err(|_| invalid("remitente inválido (SMTP_FROM)"))?;
        let builder = match settings.tls {
            SmtpTls::None => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)
            }
            SmtpTls::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host)
                    .map_err(|error| fault(&error))?
            }
            SmtpTls::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host)
                .map_err(|error| fault(&error))?,
        };
        let builder = builder.port(settings.port).timeout(Some(TIMEOUT));
        let builder = match &settings.credentials {
            Some(credentials) => builder.credentials(Credentials::new(
                credentials.username.clone(),
                credentials.password.clone(),
            )),
            None => builder,
        };
        Ok(Self {
            transport: builder.build(),
            from,
        })
    }

    fn message(&self, email: &Email, code: &CodeValidation) -> Result<Message, Fault> {
        let to = email
            .value()
            .parse::<Mailbox>()
            .map_err(|_| invalid("destinatario inválido"))?;
        Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(SUBJECT)
            .header(ContentType::TEXT_PLAIN)
            .body(body(code))
            // Defensivo: el builder solo falla sin remitente o sin
            // destinatario, y los dos están puestos arriba.
            .map_err(|_| invalid("mensaje inválido"))
    }
}

/// El texto del mensaje: el código como seis dígitos, sin separadores.
fn body(code: &CodeValidation) -> String {
    format!(
        "Tu código de verificación es {}.\n\n\
         Escríbelo en Kumenity para confirmar tu cuenta. Si no te registraste, \
         ignora este mensaje.\n",
        code.value()
    )
}

impl VerificationCodeDeliveryGateway for SmtpVerificationCodeDeliveryAdapter {
    fn deliver<'a>(
        &'a self,
        email: &'a Email,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let message = self.message(email, code)?;
            self.transport
                .send(message)
                .await
                .map_err(|error| fault(&error))?;
            Ok(())
        })
    }
}
