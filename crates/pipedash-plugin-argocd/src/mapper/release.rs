const ENVIRONMENTS: [&str; 6] = ["dev", "qa", "uat", "staging", "training", "prod"];

pub(crate) fn service_and_environment(
    name: &str, project: &str, default_environment: &str,
) -> (String, String) {
    let first_part = project.split('-').next().unwrap_or(project);

    if !ENVIRONMENTS.contains(&first_part) {
        let named = name.split_once('-').filter(|(environment, service)| {
            ENVIRONMENTS.contains(environment) && !service.is_empty()
        });
        if let Some((environment, service)) = named {
            return (service.to_string(), environment.to_string());
        }
        if !default_environment.is_empty() {
            return (name.to_string(), default_environment.to_string());
        }
    }

    for environment in [project, first_part] {
        let service = name
            .strip_prefix(environment)
            .and_then(|rest| rest.strip_prefix('-'))
            .filter(|service| !service.is_empty());
        if let Some(service) = service {
            return (service.to_string(), environment.to_string());
        }
    }

    (name.to_string(), project.to_string())
}
