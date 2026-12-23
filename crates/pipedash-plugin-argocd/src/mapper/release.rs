pub(crate) fn service_and_environment(name: &str, project: &str) -> (String, String) {
    let first_part = project.split('-').next().unwrap_or(project);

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
