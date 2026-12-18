use super::{money, BTreeMap, Entry, Kind, Progress, Tools};

impl Progress {
    pub(super) fn coverage(&self, tools: &Tools<'_>) -> String {
        let mut gaps = Vec::new();
        if self.partial {
            gaps.push("Some mail was unavailable or exceeded the local search limit.".to_string());
        }
        let count = self.review.len();
        if count > 0 {
            let noun = if count == 1 { "message needs" } else { "messages need" };
            gaps.push(format!("{count} {noun} review before the subtotal can be confirmed."));
        }
        if !gaps.is_empty() {
            tools.desk().incomplete.insert(Vec::new(), gaps.join(" "));
        }
        if count == 0 { return String::new() }
        let citations = self.review.iter().map(|id| format!("[{id}]")).collect::<Vec<_>>().join(" ");
        format!("\n\nNeeds review · excluded from the subtotal {citations}")
    }
}

pub(super) fn report(plans: Vec<Entry>) -> String {
    let mut lines = Vec::new();
    for (kind, title) in [
        (Kind::Monthly, "Confirmed monthly"),
        (Kind::Annual, "Annual plans"),
        (Kind::Possible, "Possible subscriptions, frequency unverified"),
    ] {
        let mut totals: BTreeMap<&str, i128> = BTreeMap::new();
        let mut items = Vec::new();
        for entry in plans.iter().filter(|e| e.kind == kind) {
            let Some(price) = entry.price else { continue };
            if kind != Kind::Possible {
                *totals.entry(price.0).or_default() += i128::from(price.1);
            }
            let shown = if entry.ambiguous { "amount unclear".into() } else { money(price) };
            items.push(format!("• {}  {shown} [{}]", entry.plan, entry.id));
        }
        if items.is_empty() {
            if kind == Kind::Monthly {
                lines.push("No confirmed monthly subtotal.".into());
            }
            continue;
        }
        let sums = totals.into_iter().map(|(currency, cents)| {
            let cents = if kind == Kind::Annual { (cents + 6) / 12 } else { cents };
            format!("{currency} {}.{:02}", cents / 100, cents % 100)
        }).collect::<Vec<_>>().join(", ");
        let heading = match kind {
            Kind::Annual => format!("{title} (equivalent to {sums} per month)"),
            Kind::Possible => format!("{title} (excluded)"),
            _ => format!("{title} subtotal  {sums}"),
        };
        lines.push(format!("{heading}\n{}", items.join("\n")));
    }
    lines.push("Based on 13 months of locally available mail across all allowed accounts. Monthly payments must be from the last 45 days. Trials, cancellations and variable charges are excluded.".into());
    lines.join("\n\n")
}
