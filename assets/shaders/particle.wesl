import sphynx_engine::pcn_vertex::PCN_Vertex;
import sphynx_engine::instance::InstanceData;
import package::camera::Camera;

struct VertexOutput {
	@builtin(position) position: vec4<f32>,
	@location(0) color: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> camera: Camera;

@vertex
fn vs_main(vertex: PCN_Vertex, instance: InstanceData) -> VertexOutput {
	let model_matrix = mat4x4<f32>(
		instance.model_0,
		instance.model_1,
		instance.model_2,
		instance.model_3,
	);

	var output = VertexOutput();
	output.position = camera.proj_view * model_matrix * vec4<f32>(vertex.position, 1.0);
	output.color = instance.color;
	return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
	return input.color.rgba;
}
