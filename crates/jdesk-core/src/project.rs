//! What tells one project from another: the address of its repo.

/// A repo's remote address as `host/path`, the same for its SSH and its HTTPS form. A user name, a password and a
/// token are left out. The address of a repo on this computer stays its path.
pub fn normal_remote(address: &str) -> String {
    let address = address.trim();
    let normal = match address.split_once("://") {
        Some(("file", path)) => path.to_string(),
        Some((scheme, rest)) => with_scheme(scheme, rest),
        None => short_form(address),
    };
    let normal = normal.trim_end_matches('/');
    let normal = normal.strip_suffix(".git").unwrap_or(normal);
    normal.trim_end_matches('/').to_string()
}

fn with_scheme(scheme: &str, rest: &str) -> String {
    let (server, path) = rest.split_once('/').unwrap_or((rest, ""));
    let server = without_user(server).to_lowercase();
    // The port for SSH says nothing of the one for HTTPS, so only another port for the web is kept.
    let host = match server.rsplit_once(':') {
        Some((host, "443")) if scheme == "https" => host,
        Some((host, "80")) if scheme == "http" => host,
        Some(_) if scheme.starts_with("http") => &server,
        Some((host, _)) => host,
        None => &server,
    };
    format!("{host}/{}", path.trim_start_matches('/'))
}

/// `user@host:path`, or a path on this computer.
fn short_form(address: &str) -> String {
    match address.split_once(':') {
        Some((server, path)) if !server.contains('/') => {
            let host = without_user(server).to_lowercase();
            format!("{host}/{}", path.trim_start_matches('/'))
        }
        _ => address.to_string(),
    }
}

fn without_user(server: &str) -> &str {
    server.rsplit_once('@').map_or(server, |(_, host)| host)
}

/// The last part of a normal address or of a path.
pub fn last_part(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_of_one_address_is_the_same() {
        for address in [
            "git@example.com:team/lists.git",
            "Example.com:team/lists",
            "git@example.com:/team/lists.git/",
            "ssh://git@example.com/team/lists.git",
            "ssh://git@example.com:2222/team/lists",
            "https://example.com/team/lists.git",
            "https://EXAMPLE.com:443/team/lists/",
            "https://someone:a-token@example.com/team/lists.git\n",
            "git://example.com/team/lists.git",
        ] {
            assert_eq!(
                normal_remote(address),
                "example.com/team/lists",
                "{address}"
            );
        }
    }

    #[test]
    fn different_repos_stay_apart() {
        for (address, expected) in [
            ("https://example.com/team/other", "example.com/team/other"),
            ("https://example.com/Team/lists", "example.com/Team/lists"),
            ("http://127.0.0.1:3000/a/b.git", "127.0.0.1:3000/a/b"),
            ("/srv/git/lists.git", "/srv/git/lists"),
            ("file:///srv/git/lists.git", "/srv/git/lists"),
            ("../lists", "../lists"),
            ("./odd:name", "./odd:name"),
        ] {
            assert_eq!(normal_remote(address), expected);
        }
    }

    #[test]
    fn a_project_is_named_after_the_last_part() {
        assert_eq!(last_part("example.com/team/lists"), "lists");
        assert_eq!(last_part("/work/lists/"), "lists");
        assert_eq!(last_part("lists"), "lists");
    }
}
