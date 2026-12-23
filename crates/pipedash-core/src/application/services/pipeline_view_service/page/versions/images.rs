use std::collections::{
    HashMap,
    HashSet,
};

use crate::domain::ImageVersion;

const SHARED_BY: usize = 3;
const DIGEST_LENGTH: usize = 19;

struct ImageName<'a> {
    repository: &'a str,
    tag: Option<&'a str>,
    digest: Option<&'a str>,
}

fn parse(image: &str) -> ImageName<'_> {
    let (name, digest) = match image.split_once('@') {
        Some((name, digest)) => (name, Some(digest)),
        None => (image, None),
    };
    let (repository, tag) = match name.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => (repository, Some(tag)),
        _ => (name, None),
    };
    ImageName {
        repository,
        tag,
        digest,
    }
}

fn after_service<'a>(tag: &'a str, service: &str) -> Option<&'a str> {
    let marker = format!("{service}.");
    tag.match_indices(&marker)
        .find(|(start, _)| *start == 0 || tag[..*start].ends_with(['-', '.']))
        .map(|(start, _)| &tag[start + marker.len()..])
        .filter(|rest| !rest.is_empty())
}

pub(super) fn short_tag(image: &str, service: &str) -> String {
    let name = parse(image);
    match (name.tag, name.digest) {
        (Some(tag), _) => after_service(tag, service).unwrap_or(tag).to_string(),
        (None, Some(digest)) => digest.chars().take(DIGEST_LENGTH).collect(),
        (None, None) => "latest".to_string(),
    }
}

fn base_name(image: &str) -> &str {
    let repository = parse(image).repository;
    repository.rsplit('/').next().unwrap_or(repository)
}

fn belongs_to(image: &str, service: &str) -> bool {
    base_name(image) == service
        || parse(image)
            .tag
            .is_some_and(|tag| after_service(tag, service).is_some())
}

pub(super) struct SharedImages<'a>(HashMap<&'a str, HashSet<&'a str>>);

impl<'a> SharedImages<'a> {
    pub(super) fn new(uses: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let mut services: HashMap<&str, HashSet<&str>> = HashMap::new();
        for (image, service) in uses {
            services.entry(image).or_default().insert(service);
        }
        Self(services)
    }

    fn is_shared(&self, image: &str) -> bool {
        self.0
            .get(image)
            .is_some_and(|services| services.len() >= SHARED_BY)
    }

    pub(super) fn split(
        &self, images: &[&str], service: &str,
    ) -> (Vec<ImageVersion>, Vec<ImageVersion>) {
        let own = images.iter().any(|image| belongs_to(image, service));
        let unshared = images.iter().any(|image| !self.is_shared(image));
        let version = |image: &&str| ImageVersion {
            image: image.to_string(),
            short_tag: short_tag(image, service),
        };
        let (main, others): (Vec<&str>, Vec<&str>) = images.iter().partition(|image| {
            if own {
                belongs_to(image, service)
            } else {
                !unshared || !self.is_shared(image)
            }
        });
        let mut main: Vec<ImageVersion> = main.iter().map(version).collect();
        let repositories: HashSet<&str> = main
            .iter()
            .map(|version| parse(&version.image).repository)
            .collect();
        if repositories.len() > 1 {
            for version in &mut main {
                version.short_tag = format!("{}:{}", base_name(&version.image), version.short_tag);
            }
        }
        (main, others.iter().map(version).collect())
    }
}

pub(super) fn has_multiple_versions(images: &[ImageVersion]) -> bool {
    let mut repositories = HashSet::new();
    images
        .iter()
        .any(|version| !repositories.insert(parse(&version.image).repository))
}
