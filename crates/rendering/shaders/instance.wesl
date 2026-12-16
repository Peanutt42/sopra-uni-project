struct InstanceData {
	// starts with 3 because the PCN_Vertex ends on location 2
	@location(3) model_0: vec4<f32>,
	@location(4) model_1: vec4<f32>,
	@location(5) model_2: vec4<f32>,
	@location(6) model_3: vec4<f32>,
	@location(7) rotation_0: vec3<f32>,
	@location(8) rotation_1: vec3<f32>,
	@location(9) rotation_2: vec3<f32>,
	@location(10) color: vec4<f32>,
}
