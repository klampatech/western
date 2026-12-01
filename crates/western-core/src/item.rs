use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::block::RegistryError;

/// A compact, stable handle to an item type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(u16);

impl ItemId {
    pub const fn from_raw(raw: u16) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u16 {
        self.0
    }
}

/// An item type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    /// How many of this item fit in one inventory slot.
    pub max_stack: u16,
}

/// Layer 1's item registry. Same seam as the block registry: Layer 2
/// content registers into it and Layer 1 learns nothing.
#[derive(Debug, Default)]
pub struct ItemRegistry {
    items: Vec<Item>,
    by_name: HashMap<String, ItemId>,
}

impl ItemRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, item: Item) -> Result<ItemId, RegistryError> {
        if self.by_name.contains_key(&item.name) {
            return Err(RegistryError::DuplicateName(item.name));
        }
        let raw = u16::try_from(self.items.len()).map_err(|_| RegistryError::Full)?;
        let id = ItemId::from_raw(raw);
        self.by_name.insert(item.name.clone(), id);
        self.items.push(item);
        Ok(id)
    }

    pub fn get(&self, id: ItemId) -> Option<&Item> {
        self.items.get(id.raw() as usize)
    }

    pub fn lookup(&self, name: &str) -> Option<ItemId> {
        self.by_name.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_items_and_rejects_duplicates() {
        let mut registry = ItemRegistry::new();
        let rope = registry
            .register(Item {
                name: "rope".to_string(),
                max_stack: 16,
            })
            .unwrap();

        assert_eq!(rope.raw(), 0);
        assert_eq!(registry.lookup("rope"), Some(rope));
        assert_eq!(registry.get(rope).map(|i| i.max_stack), Some(16));

        let err = registry
            .register(Item {
                name: "rope".to_string(),
                max_stack: 16,
            })
            .unwrap_err();
        assert_eq!(err, RegistryError::DuplicateName("rope".to_string()));
    }
}
