//! Resolves `SecretKeyRef` to plaintext credential strings. Drivers never see
//! the kube API — they take already-resolved [`pductl_driver::Credentials`].

use anyhow::{Context, Result, anyhow};
use k8s_openapi::api::core::v1::Secret;
use kube::{Api, Client};
use pductl_api::{PduSpec, SecretKeyRef};
use pductl_driver::Credentials;

pub async fn resolve(client: &Client, namespace: &str, spec: &PduSpec) -> Result<Credentials> {
    let mut creds = Credentials::default();

    if let Some(snmp) = &spec.snmp {
        if let Some(community_ref) = &snmp.community_ref {
            creds.snmp_community = Some(read_secret_key(client, namespace, community_ref).await?);
        }
    }

    Ok(creds)
}

async fn read_secret_key(
    client: &Client,
    namespace: &str,
    key_ref: &SecretKeyRef,
) -> Result<String> {
    let api: Api<Secret> = Api::namespaced(client.clone(), namespace);
    let secret = api
        .get(&key_ref.name)
        .await
        .with_context(|| format!("get Secret {namespace}/{}", key_ref.name))?;

    let data = secret
        .data
        .as_ref()
        .ok_or_else(|| anyhow!("Secret {namespace}/{} has no data", key_ref.name))?;
    let value = data
        .get(&key_ref.key)
        .ok_or_else(|| anyhow!("Secret {namespace}/{} missing key {}", key_ref.name, key_ref.key))?;

    String::from_utf8(value.0.clone())
        .with_context(|| format!("Secret {namespace}/{} key {} is not UTF-8", key_ref.name, key_ref.key))
}
