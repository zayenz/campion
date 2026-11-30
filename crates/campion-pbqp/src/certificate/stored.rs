//! The JSON form of a [`Certificate`], which a run record keeps when the run
//! asks for it. The type's documentation describes the form.

use std::num::NonZeroU32;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Certificate, CertifiedClique, CertifiedEdge};
use crate::bitset::Bitset;
use crate::model::NodeId;

impl Serialize for Certificate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Stored::from(self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Certificate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Stored::deserialize(deserializer).map(Self::from)
    }
}

/// The JSON form of a certificate, as [`Certificate`] describes it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    bound: i64,
    scale: NonZeroU32,
    domains: Vec<Vec<bool>>,
    projected: Vec<i64>,
    edges: Vec<StoredEdge>,
    cliques: Vec<StoredClique>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredEdge {
    first: usize,
    second: usize,
    first_deltas: Vec<i64>,
    second_deltas: Vec<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredClique {
    nodes: Vec<usize>,
    resources: Vec<Vec<StoredOption>>,
    node_potentials: Vec<i64>,
    resource_potentials: Vec<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredOption {
    node: usize,
    option: usize,
}

impl From<&Certificate> for Stored {
    fn from(certificate: &Certificate) -> Self {
        let domain = |live: &Bitset| (0..live.len()).map(|option| live.contains(option)).collect();
        let edge = |edge: &CertifiedEdge| StoredEdge {
            first: edge.first.index(),
            second: edge.second.index(),
            first_deltas: edge.deltas[0].clone(),
            second_deltas: edge.deltas[1].clone(),
        };
        let option = |&(node, option): &(NodeId, usize)| StoredOption {
            node: node.index(),
            option,
        };
        let clique = |clique: &CertifiedClique| StoredClique {
            nodes: clique.nodes.iter().map(|node| node.index()).collect(),
            resources: clique
                .resources
                .iter()
                .map(|options| options.iter().map(option).collect())
                .collect(),
            node_potentials: clique.node_potentials.clone(),
            resource_potentials: clique.resource_potentials.clone(),
        };
        Self {
            bound: certificate.bound,
            scale: certificate.scale,
            domains: certificate.domains.iter().map(domain).collect(),
            projected: certificate.projected.clone(),
            edges: certificate.edges.iter().map(edge).collect(),
            cliques: certificate.cliques.iter().map(clique).collect(),
        }
    }
}

impl From<Stored> for Certificate {
    fn from(stored: Stored) -> Self {
        let domain = |live: Vec<bool>| {
            let mut domain = Bitset::new(live.len());
            for (option, is_live) in live.into_iter().enumerate() {
                if is_live {
                    domain.insert(option);
                }
            }
            domain
        };
        let edge = |edge: StoredEdge| CertifiedEdge {
            first: NodeId::new(edge.first),
            second: NodeId::new(edge.second),
            deltas: [edge.first_deltas, edge.second_deltas],
        };
        let clique = |clique: StoredClique| CertifiedClique {
            nodes: clique.nodes.into_iter().map(NodeId::new).collect(),
            resources: clique
                .resources
                .into_iter()
                .map(|options| {
                    let option = |option: StoredOption| (NodeId::new(option.node), option.option);
                    options.into_iter().map(option).collect()
                })
                .collect(),
            node_potentials: clique.node_potentials,
            resource_potentials: clique.resource_potentials,
        };
        Self {
            bound: stored.bound,
            scale: stored.scale,
            domains: stored.domains.into_iter().map(domain).collect(),
            projected: stored.projected,
            edges: stored.edges.into_iter().map(edge).collect(),
            cliques: stored.cliques.into_iter().map(clique).collect(),
        }
    }
}
