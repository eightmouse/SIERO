use super::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Effect {
    Charge,
    Triple,
    Recast,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grant {
    pub target: String,
    pub condition: String,
    effect: Effect,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Observation {
    pub label: String,
    pub value: f64,
    pub unit: String,
    pub condition: String,
}

impl Grant {
    /// What the recipient gets from `bind`, and whether that counts.
    pub(super) fn gives(&self) -> Vec<(evaluation::Domain, bool)> {
        use evaluation::Domain::*;
        match self.effect {
            Effect::Charge => vec![(InstantCharge, true), (OwnChargeAttackDamage, true)],
            Effect::Triple => vec![(GuaranteedTripleAttack, true)],
            Effect::Recast => vec![(SkillReuse, false)],
        }
    }
}

// Resolve a chosen recipient inside each proposed frontline, before scoring.
// A recipient already providing the same capability still counts only once.
pub(super) fn bind(front: &mut [Pick; 3]) -> bool {
    for source in *front {
        for skill in &source.actor.skills {
            let Some(grant) = &skill.grant else { continue };
            let Some(p) = front.iter_mut().find(|p| p.id == grant.target && p.id != source.id) else {
                return false;
            };
            match grant.effect {
                Effect::Charge => {
                    p.tools.instant = true;
                    p.tools.ca_self = true;
                }
                Effect::Triple => p.tools.triple = true,
                Effect::Recast => {} // No extra uses without resolved cooldowns.
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_need_a_distinct_active_recipient_and_do_not_stack() {
        for (target, valid) in [("source", false), ("reserve", false), ("ally", true)] {
            let actor = Actor {
                name: "source".into(), element: Element::Dark, uncap: 3, delayed: 0,
                skills: vec![Skill {
                    grant: Some(Grant { target: target.into(), condition: "manual".into(), effect: Effect::Charge }),
                    ..Skill::default()
                }],
            };
            let ally = Actor {
                name: "ally".into(), element: Element::Dark, uncap: 3, delayed: 0, skills: vec![],
            };
            let mut front = [
                Pick { id: "source", actor: &actor, tools: Tools::default() },
                Pick { id: "ally", actor: &ally, tools: Tools::default() },
                Pick { id: "other", actor: &ally, tools: Tools::default() },
            ];
            assert_eq!(bind(&mut front), valid);
            assert_eq!(bind(&mut front), valid);
            assert_eq!(Summary::new(front, Tools::default()).instant, usize::from(valid));
            assert!(!front[0].tools.instant && !front[2].tools.instant);
            front[1].tools.ca_up = true;
            assert_eq!(pair(&front, Tools::default(), Strategy::Charge), None);
            front[2].tools.bar = 20;
            assert_eq!(pair(&front, Tools::default(), Strategy::Charge).is_some(), valid);
        }
    }
}

// One complementary pair is sufficient. Never sum magnitudes or assume uptime.
pub(super) fn pair(front: &[Pick; 3], mc: Tools, strategy: Strategy) -> Option<(usize, usize)> {
    let group = [mc, front[0].tools, front[1].tools, front[2].tools];
    for (i, a) in group.iter().enumerate() {
        for (j, b) in group.iter().enumerate() {
            if i != j && match strategy {
                Strategy::Normal => (a.echo && (b.multi || b.triple)) || (a.multi && b.personal_echo),
                Strategy::Charge => (a.ca_up || a.bar > 0) && (b.instant || b.ca_self),
                Strategy::Mixed => false,
            } {
                return Some((i, j));
            }
        }
    }
    None
}

pub(super) fn encounter(raid: &Encounter, summary: Summary, details: &mut Vec<Stat>) {
    let mut row = |label: &str, value: Option<f64>, unit, condition: &str| {
        details.push(Stat {
            group: "Encounter",
            label: label.into(),
            value,
            unit,
            condition: Some(condition.into()),
        });
    };
    if let Some(w) = &raid.window {
        let (label, count, unit) = match w.focus {
            Focus::Dispel => ("Buff removal tools", summary.dispels, "skills"),
            Focus::Debuff => ("Distinct debuff families", summary.debuffs as u16, "families"),
            _ => ("Listed skill hits", summary.hits, "hits"),
        };
        row(label, Some(count.into()), unit, "Across the kit. Uses and successful applications unverified.");
        if let Some(goal) = w.target {
            let unit = match w.focus {
                Focus::Dispel => "removals",
                Focus::Debuff => "applications",
                _ => "hits",
            };
            row("Window target", Some(goal.into()), unit, &w.clause);
        }
        row("Verified actions within window", None, "", &w.clause);
    }
    if let Some(goal) = raid.hits {
        row("Hit target", Some(goal.into()), "hits", "Timing unverified");
        row("Listed skill hits", Some(summary.hits.into()), "hits", "Across the kit, landing unverified");
    }
    if let Some(goal) = raid.debuffs {
        row("Debuff target", Some(goal as f64), "applications", "Foe resistance unresolved");
        row("Distinct debuff families", Some(summary.debuffs as f64), "families", "Across the kit");
    }
}

impl Observation {
    pub(super) fn stat(&self, owner: &str, skill: &str) -> Stat {
        Stat {
            group: "Conditional tools",
            label: format!("{owner} · {skill} · {}", self.label),
            value: Some(self.value),
            unit: match self.unit.as_str() {
                "%" => "%",
                "hits" => "hits",
                "damage" => "damage",
                "activations" => "activations",
                "use" => "use",
                "buff" => "buff",
                _ => "",
            },
            condition: Some(self.condition.clone()),
        }
    }
}
