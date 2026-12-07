use crate::{ComponentType, registered_component_types};
use hecs::{Archetype, ColumnBatchBuilder, ColumnBatchType, Entity, World};
use serde::{Deserialize, Serialize, de::Error};

pub trait ComponentsContainer: Sized {
	fn serialize(component_type: &ComponentType, archetype: &Archetype)
	-> serde_json::Result<Self>;

	fn deserialize(
		self,
		component_type: &ComponentType,
		batch_builder: &mut ColumnBatchBuilder,
	) -> serde_json::Result<()>;
}
impl ComponentsContainer for String {
	fn serialize(
		component_type: &ComponentType,
		archetype: &Archetype,
	) -> serde_json::Result<Self> {
		(component_type.serialize_json_str)(archetype)
	}

	fn deserialize(
		self,
		component_type: &ComponentType,
		batch_builder: &mut ColumnBatchBuilder,
	) -> serde_json::Result<()> {
		(component_type.deserialize_json_str)(&self, batch_builder)
	}
}
impl ComponentsContainer for serde_json::Value {
	fn serialize(
		component_type: &ComponentType,
		archetype: &Archetype,
	) -> serde_json::Result<Self> {
		(component_type.serialize_json_value)(archetype)
	}

	fn deserialize(
		self,
		component_type: &ComponentType,
		batch_builder: &mut ColumnBatchBuilder,
	) -> serde_json::Result<()> {
		(component_type.deserialize_json_value)(self, batch_builder)
	}
}

/// stores a hot-reload-persistent snapshot of a [hecs::World] that preserves field names etc. by
/// storing in JSON
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot<CC: ComponentsContainer> {
	pub archetypes: Vec<ArchetypeRecord<CC>>,
}

/// stores all entities of that archetype and the columns (<=> components) for each entity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchetypeRecord<CC: ComponentsContainer> {
	pub entities: Vec<u64>,
	pub columns: Vec<ComponentColumnRecord<CC>>,
}

/// stores the component type name as well as a JSON serialized [hecs::ArchetypeColumn]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentColumnRecord<CC: ComponentsContainer> {
	pub component_type_name: String,
	/// serialized to a json string
	/// (this is kind of the most performant way for storing the components fields across
	/// hot-reloads, since storing a serde_json::Value instead has much more memory overhead for
	/// each component)
	pub serialized_components: CC,
}

/// serializes a [hecs::World] to a [Snapshot]
pub fn serialize_snapshot<CC: ComponentsContainer>(
	world: &World,
) -> serde_json::Result<Snapshot<CC>> {
	let archetypes = world
		.archetypes()
		.filter(|archetype| !archetype.is_empty())
		.map(|archetype| {
			let entities = archetype
				.ids()
				.iter()
				.map(|&id| unsafe { world.find_entity_from_id(id) }.to_bits().get())
				.collect();

			let column_records = registered_component_types()
				.into_iter()
				.filter(|component_type| (component_type.has)(archetype))
				.map(|component_type| {
					Ok(ComponentColumnRecord {
						component_type_name: (component_type.type_name)().to_string(),
						serialized_components: CC::serialize(component_type, archetype)?,
					})
				})
				.collect::<serde_json::Result<Vec<_>>>()?;

			Ok(ArchetypeRecord {
				entities,
				columns: column_records,
			})
		})
		.collect::<serde_json::Result<Vec<_>>>()?;

	Ok(Snapshot { archetypes })
}

/// deserializes a [Snapshot] back to a [hecs::World]
pub fn deserialize_snapshot<CC: ComponentsContainer>(
	snapshot: Snapshot<CC>,
) -> serde_json::Result<World> {
	let mut world = World::new();

	for archetype in snapshot.archetypes {
		let entities = archetype
			.entities
			.into_iter()
			.map(|bits| {
				Entity::from_bits(bits).ok_or(serde_json::Error::custom(
					"snapshot contains an invalid entity id",
				))
			})
			.collect::<serde_json::Result<Vec<_>>>()?;

		let mut batch_type = ColumnBatchType::new();
		let mut known = Vec::new();
		for column in archetype.columns {
			// skip components this build doesn't know about (hot-reload compat)
			let Some(component_type) = registered_component_types()
				.into_iter()
				.find(|component_type| (component_type.type_name)() == column.component_type_name)
			else {
				continue;
			};
			(component_type.add_to_batch_type)(&mut batch_type);
			known.push((component_type, column.serialized_components));
		}

		let mut batch_builder = batch_type.into_batch(entities.len() as u32);
		for (component_type, components) in known {
			components.deserialize(component_type, &mut batch_builder)?;
		}

		let batch = batch_builder.build().map_err(|e| {
			serde_json::Error::custom(format!("column batch was left incomplete: {e}"))
		})?;

		world.spawn_column_batch_at(&entities, batch);
	}

	Ok(world)
}
