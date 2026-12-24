//! The client's IP, for the rate limits by IP (D31).

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderMap, request::Parts},
};
use std::{
    convert::Infallible,
    net::{IpAddr, Ipv6Addr, SocketAddr},
};

const X_FORWARDED_FOR: &str = "x-forwarded-for";

/// The peer address of the connection, if the server recorded it
/// (`into_make_service_with_connect_info`). An `Option`, so that a server
/// without it answers through `unexpected` instead of axum's bare 500
/// (ERR-4, like `err_4_extensions_are_optional`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectionAddress(pub Option<SocketAddr>);

impl<S: Send + Sync> FromRequestParts<S> for ConnectionAddress {
    type Rejection = Infallible;

    /// Through axum's `ConnectInfo`, which also takes the address of a
    /// `MockConnectInfo` layer (the HTTP tests, without a socket).
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            ConnectInfo::<SocketAddr>::from_request_parts(parts, state)
                .await
                .ok()
                .map(|ConnectInfo(address)| address),
        ))
    }
}

/// Where the client's IP comes from.
///
/// By default, from the connection. Behind proxies that append the address
/// they saw to `X-Forwarded-For`, `trusted_proxy_hops` says how many there
/// are: the IP is the entry that many places from the right, the one the
/// outermost trusted proxy wrote. The entries to its left are whatever the
/// client sent, so they are never trusted. Off (0) until the deployment
/// target is chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientIpSource {
    trusted_proxy_hops: usize,
}

impl ClientIpSource {
    /// The peer of the connection; `X-Forwarded-For` is ignored.
    pub fn connection() -> Self {
        Self::default()
    }

    /// `X-Forwarded-For` behind `trusted_proxy_hops` proxies (0: ignored).
    pub fn forwarded_for(trusted_proxy_hops: usize) -> Self {
        Self { trusted_proxy_hops }
    }

    pub fn trusted_proxy_hops(&self) -> usize {
        self.trusted_proxy_hops
    }

    /// The client's IP. With hops configured and a header shorter than that
    /// or an entry that is not an IP, it falls back to the connection: a
    /// request that did not come through the proxies is limited by the
    /// address it came from. `None` only without a connection address.
    pub fn resolve(&self, headers: &HeaderMap, connection: ConnectionAddress) -> Option<IpAddr> {
        let peer = connection.0.map(|address| address.ip());
        if self.trusted_proxy_hops == 0 {
            return peer;
        }
        // Several header lines are one list, in order (RFC 9110, 5.3).
        let entries: Vec<&str> = headers
            .get_all(X_FORWARDED_FOR)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .collect();
        entries
            .len()
            .checked_sub(self.trusted_proxy_hops)
            .and_then(|index| entries[index].parse().ok())
            .or(peer)
    }
}

/// The key of an IP for the limits: an IPv4 address as is, and an IPv6 one
/// by its /64 prefix, the block a single client usually holds (it can rotate
/// the rest at will).
pub fn ip_key(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let prefix = u128::from(v6) & !(u128::MAX >> 64);
            format!("{}/64", Ipv6Addr::from(prefix))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use std::net::Ipv4Addr;

    const PEER: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 40_000);

    fn peer() -> ConnectionAddress {
        ConnectionAddress(Some(PEER))
    }

    fn forwarded(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(
                "x-forwarded-for",
                HeaderValue::from_str(value).expect("invariante: cabecera de prueba válida"),
            );
        }
        headers
    }

    fn ip(text: &str) -> Option<IpAddr> {
        Some(text.parse().expect("invariante: IP de prueba válida"))
    }

    #[test]
    fn by_default_the_ip_is_the_connection_peer_and_the_header_is_ignored() {
        let resolved = ClientIpSource::default().resolve(&forwarded(&["203.0.113.7"]), peer());

        assert_eq!(resolved, ip("10.0.0.1"));
    }

    #[test]
    fn without_a_connection_address_there_is_no_ip() {
        let resolved =
            ClientIpSource::default().resolve(&HeaderMap::new(), ConnectionAddress(None));

        assert_eq!(resolved, None);
    }

    /// With one trusted proxy, its entry is the last one: what the client
    /// wrote before it is ignored.
    #[test]
    fn behind_one_proxy_the_ip_is_the_last_entry() {
        let resolved = ClientIpSource::forwarded_for(1)
            .resolve(&forwarded(&["198.51.100.9, 203.0.113.7"]), peer());

        assert_eq!(resolved, ip("203.0.113.7"));
    }

    #[test]
    fn behind_two_proxies_the_ip_is_the_second_entry_from_the_right() {
        let resolved = ClientIpSource::forwarded_for(2).resolve(
            &forwarded(&["198.51.100.9, 203.0.113.7", "192.0.2.4"]),
            peer(),
        );

        assert_eq!(resolved, ip("203.0.113.7"));
    }

    #[test]
    fn a_header_shorter_than_the_hops_falls_back_to_the_connection() {
        let resolved =
            ClientIpSource::forwarded_for(2).resolve(&forwarded(&["203.0.113.7"]), peer());

        assert_eq!(resolved, ip("10.0.0.1"));
    }

    #[test]
    fn without_the_header_it_falls_back_to_the_connection() {
        let resolved = ClientIpSource::forwarded_for(1).resolve(&HeaderMap::new(), peer());

        assert_eq!(resolved, ip("10.0.0.1"));
    }

    #[test]
    fn an_entry_that_is_not_an_ip_falls_back_to_the_connection() {
        let resolved = ClientIpSource::forwarded_for(1).resolve(&forwarded(&["unknown"]), peer());

        assert_eq!(resolved, ip("10.0.0.1"));
    }

    #[test]
    fn an_ipv4_key_is_the_address() {
        assert_eq!(
            ip_key(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))),
            "203.0.113.7"
        );
    }

    #[test]
    fn an_ipv6_key_is_its_64_prefix() {
        let a: Ipv6Addr = "2001:db8:1:2:aaaa::1"
            .parse()
            .expect("invariante: IP válida");
        let b: Ipv6Addr = "2001:db8:1:2:bbbb::9"
            .parse()
            .expect("invariante: IP válida");

        assert_eq!(ip_key(IpAddr::V6(a)), "2001:db8:1:2::/64");
        assert_eq!(ip_key(IpAddr::V6(a)), ip_key(IpAddr::V6(b)));
    }

    /// An IPv4 address seen through a dual-stack socket counts as itself.
    #[test]
    fn an_ipv4_mapped_ipv6_key_is_the_ipv4_address() {
        let mapped = Ipv4Addr::new(203, 0, 113, 7).to_ipv6_mapped();

        assert_eq!(ip_key(IpAddr::V6(mapped)), "203.0.113.7");
    }

    fn extract(request: axum::http::Request<()>) -> ConnectionAddress {
        let (mut parts, ()) = request.into_parts();
        let outcome = ready_now(ConnectionAddress::from_request_parts(&mut parts, &()));
        match outcome {
            Ok(address) => address,
            Err(never) => match never {},
        }
    }

    /// The extractor has no I/O: it is ready on the first poll.
    fn ready_now<F: std::future::Future>(future: F) -> F::Output {
        use std::task::{Context, Poll, Waker};
        let mut future = std::pin::pin!(future);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("invariante: el extractor no espera"),
        }
    }

    #[test]
    fn the_connection_address_is_the_one_the_server_recorded() {
        let mut request = axum::http::Request::new(());
        request.extensions_mut().insert(ConnectInfo(PEER));

        assert_eq!(extract(request), peer());
    }

    #[test]
    fn without_a_recorded_address_the_connection_address_is_none() {
        assert_eq!(
            extract(axum::http::Request::new(())),
            ConnectionAddress(None)
        );
    }

    /// The HTTP tests serve through `oneshot`, without a socket: axum's
    /// `MockConnectInfo` layer stands in for the server's address. A server
    /// without either still has none (above).
    #[test]
    fn a_mock_connect_info_stands_in_for_the_recorded_address() {
        let mut request = axum::http::Request::new(());
        request
            .extensions_mut()
            .insert(axum::extract::connect_info::MockConnectInfo(PEER));

        assert_eq!(extract(request), peer());
    }
}
