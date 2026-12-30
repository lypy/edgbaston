pub struct ClientResponse<T: serde::Serialize> {
    pub response: T,
}
