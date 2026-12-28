use serde::de::value::StrDeserializer;
use serde::de::Error;
use serde::{
    Deserialize,
    Deserializer,
};

use crate::domain::PipelineStatus;

fn joined_list<'de, D, T>(
    deserializer: D, parse: impl Fn(&str) -> Result<T, D::Error>,
) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw<T> {
        List(Vec<T>),
        Joined(String),
    }

    match Raw::deserialize(deserializer)? {
        Raw::List(items) => Ok(items),
        Raw::Joined(joined) => joined
            .split(',')
            .filter(|item| !item.is_empty())
            .map(parse)
            .collect(),
    }
}

pub(super) fn status_list<'de, D>(deserializer: D) -> Result<Vec<PipelineStatus>, D::Error>
where
    D: Deserializer<'de>,
{
    joined_list(deserializer, |status| {
        PipelineStatus::deserialize(StrDeserializer::<D::Error>::new(status))
    })
}

pub(super) fn id_list<'de, D>(deserializer: D) -> Result<Vec<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    joined_list(deserializer, |id| id.parse().map_err(D::Error::custom))
}
