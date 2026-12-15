//! Parts of a page that the file names but does not hold, or that hold themselves. hayro leaves them
//! out without a word, and writes in another font where a font is gone.

use hayro_syntax::object::{Array, Dict, ObjectIdentifier, Stream};
use hayro_syntax::page::{Page, Resources};
use std::collections::HashSet;

/// Enough for a thick book. What is named after that is taken to be there.
const MOST_LOOKS: usize = 20_000;

/// Looks through the pages of one file.
#[derive(Default)]
pub struct Lost {
    seen: HashSet<ObjectIdentifier>,
    looks: usize,
}

/// What is gone of a page.
#[derive(Default)]
pub struct Gone {
    /// A part of its drawing, or all of it.
    pub drawing: bool,
    pub font: bool,
}

impl Lost {
    pub fn of(&mut self, page: &Page<'_>) -> Gone {
        let mut gone = Gone { drawing: drawing_is_gone(page), font: false };
        let first = page.resources();
        self.names(first, &mut gone);
        let mut forms = self.forms(first, &mut gone);
        while let Some(form) = forms.pop() {
            self.names(&form, &mut gone);
            forms.extend(self.forms(&form, &mut gone));
        }
        gone
    }

    fn look(&mut self) -> bool {
        self.looks += 1;
        self.looks <= MOST_LOOKS
    }

    fn names(&mut self, resources: &Resources<'_>, gone: &mut Gone) {
        gone.font |= resources.fonts.keys().any(|name| self.look() && resources.get_font(&name).is_none());
    }

    /// What the forms draw with that are seen here for the first time.
    fn forms<'a>(&mut self, resources: &Resources<'a>, gone: &mut Gone) -> Vec<Resources<'a>> {
        let mut found = Vec::new();
        for name in resources.x_objects.keys() {
            if !self.look() {
                break;
            }
            let Some(form) = resources.get_x_object(&name) else {
                gone.drawing = true;
                continue;
            };
            let new = resources.x_objects.get_ref(&name).is_none_or(|id| self.seen.insert(id.into()));
            if let Some(its) = form.dict().get::<Dict<'_>>(b"Resources").filter(|_| new) {
                found.push(Resources::new(its));
            }
        }
        found
    }
}

fn drawing_is_gone(page: &Page<'_>) -> bool {
    let page_dict = page.raw();
    page_dict.contains_key(b"Contents")
        && match page_dict.get::<Array<'_>>(b"Contents") {
            Some(parts) => parts.raw_iter().count() > parts.filter_iter::<Stream<'_>>().count(),
            None => page.page_stream().is_none(),
        }
}
