use proc_macro::TokenStream;
use quote::quote;
use syn::DeriveInput;

mod layout;

/// derive proc macro to auto-implement the Vertex trait
#[proc_macro_derive(Vertex)]
pub fn vertex_derive(input: TokenStream) -> TokenStream {
	let input = syn::parse_macro_input!(input as DeriveInput);

	layout::expand(
		&input,
		quote!(Vertex),
		quote!(::wgpu::VertexStepMode::Vertex),
	)
	.into()
}

/// derive proc macro to auto-implement the InstanceData trait
#[proc_macro_derive(InstanceData)]
pub fn instance_data_derive(input: TokenStream) -> TokenStream {
	let input = syn::parse_macro_input!(input as DeriveInput);

	layout::expand(
		&input,
		quote!(InstanceData),
		quote!(::wgpu::VertexStepMode::Instance),
	)
	.into()
}
