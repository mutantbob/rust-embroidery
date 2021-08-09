use hashbrown::raw::RawTable;

use hashbrown::hash_map::DefaultHashBuilder;
use std::borrow::Borrow;
use std::hash::{BuildHasher, Hash};
use std::mem;

/// copy of hashbrown::hash_map::make_hash()
#[cfg_attr(feature = "inline-more", inline)]
pub(crate) fn make_hash<K, Q, S>(hash_builder: &S, val: &Q) -> u64
where
    K: Borrow<Q>,
    Q: Hash + ?Sized,
    S: BuildHasher,
{
    use core::hash::Hasher;
    let mut state = hash_builder.build_hasher();
    val.hash(&mut state);
    state.finish()
}

/// copy of hashbrown::hash_map::make_hasher()
#[cfg_attr(feature = "inline-more", inline)]
pub(crate) fn make_hasher<K, Q, V, S>(hash_builder: &S) -> impl Fn(&(Q, V)) -> u64 + '_
where
    K: Borrow<Q>,
    Q: Hash,
    S: BuildHasher,
{
    move |val| make_hash::<K, Q, S>(hash_builder, &val.0)
}

/// Ensures that a single closure type across uses of this which, in turn prevents multiple
/// instances of any functions like RawTable::reserve from being generated
#[cfg_attr(feature = "inline-more", inline)]
fn equivalent_key<Q, K, V>(k: &Q) -> impl Fn(&(K, V)) -> bool + '_
where
    K: Borrow<Q>,
    Q: ?Sized + Eq,
{
    move |x| k.eq(x.0.borrow())
}

//

pub trait AlternateKey<O>: Hash {
    fn eq(&self, arg: &O) -> bool;
}

//

pub struct DualKeyHashMap<K, V, S = DefaultHashBuilder> {
    hash_builder: S,
    base: RawTable<(K, V)>,
}

impl<K: Hash + Eq, V, S: BuildHasher + Default> DualKeyHashMap<K, V, S> {
    pub fn new() -> DualKeyHashMap<K, V, S> {
        Self::default()
    }
}

impl<K: Hash + Eq, V, S: BuildHasher + Default> Default for DualKeyHashMap<K, V, S> {
    fn default() -> DualKeyHashMap<K, V, S> {
        DualKeyHashMap {
            hash_builder: Default::default(),
            base: Default::default(),
        }
    }
}
impl<K: Hash + Eq, V, S: BuildHasher> DualKeyHashMap<K, V, S> {
    pub fn insert(&mut self, key1: K, val1: V) -> Option<V> {
        let hash = make_hash::<K, _, S>(&self.hash_builder, &key1);
        //println!("{}", hash);

        if let Some((_, item)) = self.base.get_mut(hash, equivalent_key(&key1)) {
            Some(mem::replace(item, val1))
        } else {
            self.base.insert(
                hash,
                (key1, val1),
                make_hasher::<K, _, V, S>(&self.hash_builder),
            );
            None
        }
    }

    #[inline]
    pub fn get<Q: ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        // Avoid `Option::map` because it bloats LLVM IR.
        match self.get_inner(k) {
            Some(&(_, ref v)) => Some(v),
            None => None,
        }
    }

    fn get_inner<Q: ?Sized>(&self, k: &Q) -> Option<&(K, V)>
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        let hash = make_hash::<K, Q, S>(&self.hash_builder, k);
        self.base.get(hash, equivalent_key(k))
    }

    pub fn get2<M>(&self, k: &M) -> Option<&V>
    where
        M: AlternateKey<K>,
    {
        let hash = make_hash::<M, M, S>(&self.hash_builder, k);
        match self
            .base
            .get(hash, |(k2, _)| <M as AlternateKey<K>>::eq(k, k2))
        {
            Some(&(_, ref v)) => Some(v),
            None => None,
        }
    }

    pub fn len(&self) -> usize {
        self.base.len()
    }

    pub fn is_empty(&self) -> bool {
        self.base.len() < 1
    }

    pub fn clear(&mut self) {
        self.base.clear()
    }
}

#[cfg(test)]
mod test {
    use crate::optimize::dual_key_hash_map::{make_hash, DualKeyHashMap};
    use crate::optimize::search_context::{CostKey, RefCostKey};
    use crate::optimize::AdjacentRegion;
    use crate::optimize::{PlanCostLog, RegionPlanCandidate};
    use hashbrown::hash_map::DefaultHashBuilder;
    use std::hash::BuildHasher;

    #[test]
    fn test1() {
        type K = CostKey;

        let mut map: DualKeyHashMap<CostKey, PlanCostLog> = DualKeyHashMap::new();

        type S = DefaultHashBuilder;

        let key1 = CostKey {
            roots: vec![1, 2],
            plans: vec![],
        };

        let old = map.insert(key1.clone(), PlanCostLog::Canyon(0.));
        println!("{:?}", old);
        assert!(matches!(old, None));

        let old = map.insert(key1.clone(), PlanCostLog::Canyon(1.));
        println!("{:?}", old);

        assert!(matches!(old, Some(x) if matches!(x, PlanCostLog::Canyon(c) if c==0.)));

        let key2 = RefCostKey {
            roots: &[1, 2],
            plans: &[],
        };

        let hash1 = make_hash::<K, K, S>(&map.hash_builder, &key1);
        let hash2 = make_hash::<RefCostKey, RefCostKey, S>(&map.hash_builder, &key2);

        println!(
            " hash {} {} {}",
            hash1,
            if hash1 == hash2 { "==" } else { "!=" },
            hash2
        );

        assert_eq!(hash1, hash2);

        let val = map.get2(&key2);
        println!("{:?}", val);
        assert!(matches!(val, Some(x) if matches!(x, PlanCostLog::Canyon(c) if *c==1.)));
    }

    fn compare_keys<S>(hash_builder: &S, k1: &CostKey, k2: &RefCostKey)
    where
        S: BuildHasher,
    {
        let hash1 = make_hash::<CostKey, CostKey, S>(hash_builder, k1);
        let hash2 = make_hash::<RefCostKey, RefCostKey, S>(hash_builder, k2);
        assert_eq!(hash1, hash2)
    }

    #[test]
    fn test2() {
        let hash_builder = DefaultHashBuilder::default();

        let rpc1 = RegionPlanCandidate {
            this_region: 0,
            row_increasing: false,
            left_to_right0: false,
            above: AdjacentRegion::None,
            below: AdjacentRegion::None,
            tail_escape_forbidden: false,
        };
        compare_keys(
            &hash_builder,
            &CostKey {
                roots: vec![17],
                plans: vec![Some(rpc1.clone())],
            },
            &RefCostKey {
                roots: &[17],
                plans: &[Some(rpc1)],
            },
        );

        let rpc2 = RegionPlanCandidate {
            this_region: 2,
            row_increasing: false,
            left_to_right0: false,
            above: AdjacentRegion::Regular(vec![2]),
            below: AdjacentRegion::None,
            tail_escape_forbidden: false,
        };

        compare_keys(
            &hash_builder,
            &CostKey {
                roots: vec![8, 5],
                plans: vec![Some(rpc2.clone())],
            },
            &RefCostKey {
                roots: &[8, 5],
                plans: &[Some(rpc2)],
            },
        );
    }
}
