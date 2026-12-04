import sphynx_engine::math::{PI, distribution_ggx, geometry_smith, fresnel_schlick};

struct Light {
	position: vec3<f32>,
	color: vec3<f32>,
}

fn light_equation(
	f0: vec3<f32>,
	light: Light,
	cam_pos: vec3<f32>,
	frag_pos: vec3<f32>,
	frag_color: vec3<f32>,
	frag_normal: vec3<f32>,
	metallic: f32,
	roughness: f32,
) -> vec3<f32> {
	// calculate per-light radiance
	let n = normalize(frag_normal);
	let v = normalize(cam_pos - frag_pos);
	let l = normalize(light.position - frag_pos);
	let h = normalize(v + l);
	let distance = length(l);
	let attenuation = 1.0 / (distance * distance);
	let radiance = light.color * attenuation;

	// Cook-Torrance BRDF
	let ndf = distribution_ggx(n, h, roughness);
	let g = geometry_smith(n, v, l, roughness);
	let f = fresnel_schlick(clamp(dot(h, v), 0.0, 1.0), f0);

	let numerator = ndf * g * f;
	let denominator = 4.0 * max(dot(n, v), 0.0) * max(dot(n, l), 0.0)
        + 0.0001; // + 0.0001 to prevent divide by zero
	let specular = numerator / denominator;

	// k_s is equal to Fresnel
	let k_s = f;
	// for energy conservation, the diffuse and specular light can't
	// be above 1.0 (unless the surface emits light); to preserve this
	// relationship the diffuse component (k_d) should equal 1.0 - k_s.
	var k_d = vec3<f32>(1.0) - k_s;
	// multiply k_d by the inverse metalness such that only non-metals
	// have diffuse lighting, or a linear blend if partly metal (pure metals
	// have no diffuse light).
	k_d *= 1.0 - metallic;

	// scale light by n_dot_l
	let n_dot_l = max(dot(n, l), 0.0);

	// add to outgoing radiance Lo
	return (k_d * frag_color / PI + specular) * radiance
        * n_dot_l; // note that we already multiplied the BRDF by the Fresnel (k_s) so we won't multiply by k_s again
}
