use super::*;

pub(crate) fn insert_node(
    nodes: &mut Vec<VisualNode>,
    index: &mut HashMap<String, usize>,
    person: &PersonSummary,
    center: NodePoint,
    role: NodeRole,
) -> usize {
    if let Some(existing_idx) = index.get(&person.person_id).copied() {
        if let Some(existing) = nodes.get_mut(existing_idx) {
            if role_priority(role) > role_priority(existing.role) {
                existing.role = role;
            }
            if role == NodeRole::Root {
                existing.center = center;
            }
            if existing.gender.is_none() && person.gender.is_some() {
                existing.gender = person.gender.clone();
            }
            if !existing.has_portrait && person.portrait_url.is_some() {
                let exists = person
                    .portrait_url
                    .as_deref()
                    .is_some_and(|p| std::path::Path::new(p).exists());
                if exists {
                    existing.has_portrait = true;
                    existing.portrait_url = person.portrait_url.clone();
                }
            }
            if existing.years_label.is_none() {
                existing.years_label = person_year_span(person);
            }
            existing.has_parents |= person.has_parents;
            existing.has_children |= person.has_children;
            existing.has_spouse |= person.has_spouse;
        }
        return existing_idx;
    }

    let person_id = person.person_id.clone();
    let node = VisualNode {
        person_id: person_id.clone(),
        name: display_name(person),
        center,
        role,
        is_stub: person.is_stub == 1,
        gender: person.gender.clone(),
        has_portrait: person
            .portrait_url
            .as_deref()
            .is_some_and(|p| std::path::Path::new(p).exists()),
        portrait_url: person.portrait_url.clone(),
        years_label: person_year_span(person),
        has_parents: person.has_parents,
        has_children: person.has_children,
        has_spouse: person.has_spouse,
    };
    let idx = nodes.len();
    nodes.push(node);
    index.insert(person_id, idx);
    idx
}

const fn role_priority(role: NodeRole) -> u8 {
    match role {
        NodeRole::Root => 4,
        NodeRole::Child => 3,
        NodeRole::Spouse => 2,
        NodeRole::Ancestor => 1,
        NodeRole::Sibling => 1,
    }
}
