//! Split odoc requests from P4V. An audit token identifies a process, not an action:
//! only the one-shot `open` launcher is useful here, never a running Finder instance.
use std::collections::VecDeque;

/// Opaque Darwin audit_token_t (eight 32-bit words). Compare the entire value, including
/// the process generation: a reused PID must never retrieve an earlier request.
#[repr(C, align(4))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct OpenId([u8; 32]);

impl OpenId {
    pub(super) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut token = Self(bytes.try_into().ok()?);
        if token.0 == [0; 32] {
            return None;
        }
        unsafe extern "C" {
            fn proc_pidpath_audittoken(
                token: *mut OpenId,
                buffer: *mut libc::c_void,
                size: u32,
            ) -> libc::c_int;
        }
        let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: token has the size/alignment of audit_token_t; libproc only writes to
        // the supplied path buffer and does not retain either pointer (macOS 11+).
        let n = unsafe {
            proc_pidpath_audittoken(&mut token, path.as_mut_ptr().cast(), path.len() as u32)
        };
        // Cold start: `open` often exits before AppKit delivers either event. Its token
        // remains distinct. In both cases we additionally require a P4V depot/workspace pair.
        if n <= 0 {
            return (std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH))
                .then_some(token);
        }
        path.starts_with(b"/usr/bin/open\0").then_some(token)
    }
}

/// Bound memory even if one side never arrives. Eviction can lose a request, never
/// transfer its path to another sender. A consumed or invalid request stays closed.
const MAX_REQUESTS: usize = 1024;
const INCOMPLETE: &str = "No unambiguous comparison pair. Open both files together.";

#[derive(Default)]
pub(super) struct SplitOpens {
    recent: VecDeque<(OpenId, Option<String>)>,
}

impl SplitOpens {
    /// `None` means the other half of this particular invocation has not arrived yet.
    pub(super) fn receive(
        &mut self,
        id: Option<OpenId>,
        paths: Option<Vec<String>>,
    ) -> Result<Option<Vec<String>>, &'static str> {
        let previous = id.and_then(|id| self.recent.iter_mut().find(|(key, _)| *key == id));
        if let Some((_, pending)) = previous {
            let first = pending.take().ok_or(INCOMPLETE)?;
            let mut paths = paths.filter(|p| p.len() == 1).ok_or(INCOMPLETE)?;
            let second = paths.pop().unwrap();
            // LaunchServices can reorder the two files. Only assign roles *after* the
            // identity match. Never search other requests for a likely filename.
            let pair = match (p4v_temp(&first), p4v_temp(&second)) {
                (true, false) => vec![first, second],
                (false, true) => vec![second, first],
                _ => return Err(INCOMPLETE),
            };
            return Ok(Some(pair));
        }
        if let Some(id) = id {
            if self.recent.len() == MAX_REQUESTS {
                self.recent.pop_front();
            }
            if let Some([path]) = paths.as_deref() {
                self.recent.push_back((id, Some(path.clone())));
                return Ok(None);
            }
            self.recent.push_back((id, None));
        }
        match paths {
            Some(paths) if (2..=4).contains(&paths.len()) => Ok(Some(paths)),
            Some(paths) if paths.len() == 1 => Err(INCOMPLETE),
            _ => Err("Invalid document list. Select two files to compare."),
        }
    }
}

/// P4V exports the depot revision under /tmp/<user>(p4v)/<connection>/… .
/// NSURL may have resolved /tmp to /private/tmp. A '#' in a workspace filename
/// or a similarly named subdirectory is not sufficient to identify a depot file.
fn p4v_temp(path: &str) -> bool {
    path.strip_prefix("/private/tmp/")
        .or_else(|| path.strip_prefix("/tmp/"))
        .and_then(|tail| tail.split_once('/'))
        .is_some_and(|(owner, rest)| owner.ends_with("(p4v)") && rest.contains('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: OpenId = OpenId([1; 32]);
    const B: OpenId = OpenId([2; 32]);
    const AL: &str = "/private/tmp/sun(p4v)/server/depot/maps/README#4.md";
    const AR: &str = "/workspace/maps/README.md";
    const BL: &str = "/tmp/sun(p4v)/server/depot/maps/builder#2.md";
    const BR: &str = "/workspace/maps/builder.md";

    fn one(path: &str) -> Option<Vec<String>> {
        Some(vec![path.into()])
    }

    #[test]
    fn each_permutation_of_two_concurrent_diffs_is_ordered_by_role() {
        let events = [(A, AL), (B, BL), (A, AR), (B, BR)];
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    if a == b || a == c || b == c {
                        continue;
                    }
                    let mut split = SplitOpens::default();
                    let mut output = Vec::new();
                    for i in [a, b, c, 6 - a - b - c] {
                        let (id, path) = events[i];
                        output.extend(split.receive(Some(id), one(path)).unwrap());
                    }
                    output.sort();
                    assert_eq!(output, [[AL, AR], [BL, BR]]);
                }
            }
        }
    }

    #[test]
    fn identical_names_even_with_reused_pid_do_not_share_paths() {
        let mut next = A;
        next.0[31] += 1;
        let mut split = SplitOpens::default();
        let other_left = "/tmp/sun(p4v)/server/depot/other/README#4.md";
        let other_right = "/workspace/other/README.md";
        for (id, path) in [(A, AL), (next, other_right)] {
            assert!(split.receive(Some(id), one(path)).unwrap().is_none());
        }
        assert_eq!(
            split.receive(Some(next), one(other_left)).unwrap().unwrap(),
            [other_left, other_right]
        );
        assert_eq!(split.receive(Some(A), one(AR)).unwrap().unwrap(), [AL, AR]);
    }

    #[test]
    fn missing_identity_ambiguous_roles_and_damaged_requests_fail_closed() {
        assert!(OpenId::from_bytes(&[0; 32]).is_none());
        assert!(OpenId::from_bytes(&[4; 16]).is_none());
        let mut split = SplitOpens::default();
        assert!(split.receive(None, one(AL)).is_err());
        for (first, second) in [
            (AL, one(BL)),
            (AR, one(BR)),
            (AR, one("/ws/sun(p4v)/README#4.md")),
            (AL, None),
            (AL, Some(vec![AR.into(), BR.into()])),
        ] {
            let mut split = SplitOpens::default();
            assert!(split.receive(Some(A), one(first)).unwrap().is_none());
            assert!(split.receive(Some(A), second).is_err());
            assert!(split.receive(Some(A), one(AR)).is_err());
        }
    }

    #[test]
    fn completed_or_evicted_invocations_cannot_leak_to_another_diff() {
        let mut split = SplitOpens::default();
        assert!(split.receive(Some(A), one(AL)).unwrap().is_none());
        let intact = Some(vec![BR.to_owned(), AR.to_owned()]);
        assert_eq!(split.receive(Some(B), intact.clone()).unwrap(), intact);
        assert!(split.receive(Some(B), one(AR)).is_err());
        assert_eq!(split.receive(Some(A), one(AR)).unwrap().unwrap(), [AL, AR]);
        assert!(split.receive(Some(A), one(BL)).is_err());
        for i in 0..=MAX_REQUESTS {
            let mut id = OpenId([3; 32]);
            id.0[..4].copy_from_slice(&(i as u32).to_ne_bytes());
            assert!(split.receive(Some(id), one(AL)).unwrap().is_none());
        }
        assert_eq!(split.recent.len(), MAX_REQUESTS);
        assert!(split.receive(Some(B), one(BR)).unwrap().is_none());
    }
}
