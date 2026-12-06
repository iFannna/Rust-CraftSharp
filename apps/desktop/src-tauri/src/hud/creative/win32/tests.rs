use super::*;

fn clip(left: i32, top: i32, right: i32, bottom: i32) -> Clip {
    Clip {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn damage_merges_overlapping_regions() {
    let mut damage = Damage::default();
    damage.add(clip(0, 0, 10, 10));
    damage.add(clip(5, 5, 15, 15));
    assert_eq!(damage.regions.len(), 1);
    assert_eq!(damage.regions[0], clip(0, 0, 15, 15));
}

#[test]
fn damage_keeps_disjoint_regions_separate() {
    let mut damage = Damage::default();
    damage.add(clip(0, 0, 5, 5));
    damage.add(clip(20, 20, 25, 25));
    assert_eq!(damage.regions.len(), 2);
}

#[test]
fn damage_merges_overflow_into_single_region() {
    let mut damage = Damage::default();
    for index in 0..=MAX_REGIONS {
        let x = index as i32 * 100;
        damage.add(clip(x, 0, x + 10, 10));
    }
    assert_eq!(damage.regions.len(), 1);
    assert_eq!(
        damage.regions[0],
        clip(0, 0, MAX_REGIONS as i32 * 100 + 10, 10)
    );
}
