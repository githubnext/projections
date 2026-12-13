//! What the viewer answers a request without its token: its proof that it holds the token (`GET /proof?challenge=C`,
//! [`super::address::proof`]), for a page that lost its server and checks the one now at its URL before sending the
//! token there; and otherwise a page saying how to get the link, never the link itself.

use axum::{
    extract::Request,
    http::{Method, StatusCode},
    response::Response,
};

use super::{
    Shared,
    routes::{bytes_response, text},
};

/// Where a page asks for the proof.
const PROOF_PATH: &str = "/proof";
/// What any request without the token gets, the bare port's included: what the viewer is and how to get its link,
/// never the link itself. Only the person's own agent or terminal has the token; a page that redirected the bare port
/// to it would hand it to anything on the machine that can reach the port.
const NEEDS_LINK: &str = include_str!("needs-link.html");
/// The policy of the page above: no script, no requests.
const NEEDS_LINK_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

/// The answer to a request for the proof, for the viewer holding `token`: the proof for its challenge, or 400 for one
/// it won't sign. `None` for any other request.
pub(super) fn answer(token: &str, request: &Request) -> Option<Response> {
    if request.uri().path() != PROOF_PATH || request.method() != Method::GET {
        return None;
    }
    let challenge = super::pages::query_map(request.uri().query().unwrap_or_default())
        .remove("challenge")
        .unwrap_or_default();
    Some(match super::address::proof(token, &challenge) {
        Some(signed) => text(StatusCode::OK, &signed),
        None => text(StatusCode::BAD_REQUEST, "A proof needs a challenge of 32 to 128 hex digits"),
    })
}

/// What a request without the token gets: the proof (`answer`), else, for a GET, the page saying how to get the link
/// (404), and otherwise a plain 404.
pub(super) fn without_token(shared: &Shared, request: &Request) -> Response {
    if let Some(proof) = answer(&shared.token, request) {
        return proof;
    }
    shared.seen.without_token();
    if request.method() != Method::GET {
        return text(StatusCode::NOT_FOUND, "Not found");
    }
    let mut response = bytes_response(NEEDS_LINK.as_bytes().to_vec(), "text/html; charset=utf-8", Some(NEEDS_LINK_CSP));
    *response.status_mut() = StatusCode::NOT_FOUND;
    response
}
