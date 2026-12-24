//! Keeps Split File, Select Cases and the step logs in line with undo and redo of the data.

use crate::dataset::Dataset;
use crate::pipeline::ActiveFilter;
use crate::recipe::RecipeStep;

/// Split variable, active filter, transform history, recipe steps.
pub type ViewTuple = (Option<String>, Option<ActiveFilter>, Vec<String>, Vec<RecipeStep>);

/// Views to show after undoing (or redoing) one change of the data.
///
/// `target` was stored with the change, `base` is what the views were right after it, and
/// `current` is what they are now. Where `current` differs from `base`, the user set the split or
/// filter after the change, so it stays on: undoing a cell edit must not switch a filter off.
pub fn merge_views(
    target: ViewTuple,
    base: &ViewTuple,
    current: ViewTuple,
    current_ds: &Dataset,
    restored_ds: &Dataset,
) -> ViewTuple {
    // The change being undone may have renamed the variable the split or filter uses.
    let restored_name = |name: &str| -> Option<String> {
        if restored_ds.col_index(name).is_some() {
            return Some(name.to_string());
        }
        let i = current_ds.col_index(name)?;
        (current_ds.variables.len() == restored_ds.variables.len())
            .then(|| restored_ds.variables[i].name.clone())
    };
    let split = if current.0 == base.0 {
        target.0
    } else {
        current.0.as_deref().and_then(restored_name)
    };
    let filter = if current.1 == base.1 {
        target.1
    } else {
        current
            .1
            .and_then(|f| Some(ActiveFilter::new(restored_name(&f.col_name)?, f.operator, f.value)))
    };
    (split, filter, merge_log(target.2, base.2.len(), current.2), merge_log(target.3, base.3.len(), current.3))
}

/// Logs only grow, so entries past `base_len` were added after the change and are kept.
fn merge_log<T>(mut target: Vec<T>, base_len: usize, mut current: Vec<T>) -> Vec<T> {
    if current.len() < base_len {
        return current; // cleared by the user
    }
    target.extend(current.drain(base_len..));
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    fn views(split: Option<&str>, filter: Option<&str>, log: &[&str]) -> ViewTuple {
        (
            split.map(str::to_string),
            filter.map(|c| ActiveFilter::new(c.into(), "==".into(), "1".into())),
            log.iter().map(|s| s.to_string()).collect(),
            Vec::new(),
        )
    }

    fn data(names: &[&str]) -> Dataset {
        let mut ds = Dataset::new_blank(1, names.len());
        for (v, n) in ds.variables.iter_mut().zip(names) {
            v.name = n.to_string();
        }
        ds
    }

    #[test]
    fn filter_set_after_the_edit_stays_on() {
        let ds = data(&["a", "b"]);
        let plain = views(None, None, &[]);
        let got = merge_views(plain.clone(), &plain, views(Some("b"), Some("a"), &["x"]), &ds, &ds);
        assert_eq!(got.0.as_deref(), Some("b"));
        assert_eq!(got.1.unwrap().label, "a == 1");
        assert_eq!(got.2, ["x"]);
    }

    #[test]
    fn filter_dropped_by_the_change_comes_back() {
        let got = merge_views(
            views(None, Some("b"), &["old"]),
            &views(None, None, &["old", "deleted b"]),
            views(None, None, &["old", "deleted b"]),
            &data(&["a"]),
            &data(&["a", "b"]),
        );
        assert_eq!(got.1.unwrap().col_name, "b");
        assert_eq!(got.2, ["old"]);
    }

    #[test]
    fn filter_follows_an_undone_rename_and_leaves_with_its_variable() {
        let plain = views(None, None, &[]);
        let on = |c| views(None, Some(c), &[]);
        let got = merge_views(plain.clone(), &plain, on("new"), &data(&["a", "new"]), &data(&["a", "old"]));
        assert_eq!(got.1.unwrap().label, "old == 1");
        let got = merge_views(plain.clone(), &plain, on("new"), &data(&["a", "new"]), &data(&["a"]));
        assert!(got.1.is_none());
    }
}
