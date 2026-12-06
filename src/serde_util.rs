//! Serde helpers shared by the response types.

/// A Unix time where the API sends `0` (or nothing) for "not yet".
pub(crate) mod stamp {
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<i64>, D::Error> {
        Ok(Option::<i64>::deserialize(deserializer)?.filter(|t| *t != 0))
    }

    pub(crate) fn serialize<S: Serializer>(
        value: &Option<i64>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(value.unwrap_or(0))
    }
}

/// Text where the API sends `""` (or nothing) for "none".
pub(crate) mod text {
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<String>, D::Error> {
        Ok(Option::<String>::deserialize(deserializer)?.filter(|t| !t.is_empty()))
    }

    pub(crate) fn serialize<S: Serializer>(
        value: &Option<String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(value.as_deref().unwrap_or(""))
    }
}

/// `null` for a list reads as an empty list.
#[cfg_attr(not(feature = "client"), allow(dead_code))]
pub(crate) fn list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    use serde::Deserialize;
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Sample {
        #[serde(with = "super::stamp")]
        at: Option<i64>,
        #[serde(with = "super::text")]
        name: Option<String>,
        #[serde(deserialize_with = "super::list")]
        items: Vec<i64>,
    }

    #[test]
    fn zero_empty_and_null_mean_none() {
        let s: Sample = serde_json::from_str(r#"{"at":0,"name":"","items":null}"#).unwrap();
        assert_eq!(s, Sample::default());
        let s: Sample = serde_json::from_str(r#"{}"#).unwrap();
        assert_eq!(s, Sample::default());
        let s: Sample = serde_json::from_str(r#"{"at":5,"name":"a","items":[1]}"#).unwrap();
        assert_eq!(
            s,
            Sample {
                at: Some(5),
                name: Some("a".into()),
                items: vec![1]
            }
        );
        assert_eq!(
            serde_json::to_string(&Sample::default()).unwrap(),
            r#"{"at":0,"name":"","items":[]}"#
        );
    }
}
