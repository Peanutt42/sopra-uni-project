//! shared code for the `Vertex` and `InstanceData` derives
//!
//! both derives map rust struct fields to `wgpu::VertexAttribute`s. the generated shader
//! locations are local to the buffer (starting at 0). the rendering crate resolves the final
//! locations from the shaders reflection when a pipeline is created.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Expr, Fields, Lit, Type};

/// generates the layout trait impl for a derive input
pub(crate) fn expand(
	input: &DeriveInput,
	trait_name: TokenStream,
	step_mode: TokenStream,
) -> TokenStream {
	match expand_inner(input, &trait_name, &step_mode) {
		Ok(tokens) => tokens,
		Err(error) => error.to_compile_error(),
	}
}

fn expand_inner(
	input: &DeriveInput,
	trait_name: &TokenStream,
	step_mode: &TokenStream,
) -> Result<TokenStream, syn::Error> {
	let struct_name = &input.ident;
	let fields = match &input.data {
		Data::Struct(data) => match &data.fields {
			Fields::Named(fields) => &fields.named,
			Fields::Unnamed(_) => {
				return Err(syn::Error::new_spanned(
					struct_name,
					"vertex layouts require named struct fields",
				));
			}
			Fields::Unit => {
				return Err(syn::Error::new_spanned(
					struct_name,
					"vertex layouts require at least one named field",
				));
			}
		},
		_ => {
			return Err(syn::Error::new_spanned(
				struct_name,
				"vertex layouts can only be derived for structs",
			));
		}
	};

	let mut location = 0usize;
	let mut attributes = Vec::new();
	let mut names = Vec::new();
	for field in fields {
		let field_name = field.ident.as_ref().expect("named field");
		let field_layout = FieldLayout::parse(&field.ty)?;

		for column in 0..field_layout.columns {
			let name = if field_layout.columns == 1 {
				field_name.to_string()
			} else {
				format!("{field_name}_{column}")
			};
			names.push(name);
			let format = format_tokens(field_layout.scalar, field_layout.components)?;
			let offset = if field_layout.columns == 1 {
				quote! {
					::core::mem::offset_of!(#struct_name, #field_name) as u64
				}
			} else {
				let element_type = &field_layout.element_type;
				quote! {
					::core::mem::offset_of!(#struct_name, #field_name) as u64
						+ (#column as u64) * ::core::mem::size_of::<#element_type>() as u64
				}
			};
			let shader_location = location as u32;
			location += 1;

			attributes.push(quote! {
				::wgpu::VertexAttribute {
					format: #format,
					offset: #offset,
					shader_location: #shader_location,
				}
			});
		}
	}

	// for desc_with_names, the type VertexLayoutInfo must be imported by macro caller,
	// as sphynx_rendering could be both crate or extern crate and the extra macro input parsing is
	// not worth it
	Ok(quote! {
		impl #trait_name for #struct_name {
			fn desc() -> ::wgpu::VertexBufferLayout<'static> {
				::wgpu::VertexBufferLayout {
					array_stride: ::core::mem::size_of::<#struct_name>() as ::wgpu::BufferAddress,
					step_mode: #step_mode,
					attributes: &[
						#(#attributes),*
					],
				}
			}

			fn desc_with_names() -> VertexLayoutInfo {
				VertexLayoutInfo {
					layout: Self::desc(),
					attribute_names: &[#(#names),*],
				}
			}
		}
	})
}

#[derive(Clone, Copy)]
enum Scalar {
	F32,
	U32,
	I32,
}

struct FieldLayout {
	scalar: Scalar,
	/// components of a single attribute (vector length, or matrix column length)
	components: usize,
	/// one attribute per matrix column, 1 for scalars and vectors
	columns: usize,
	/// element type used to compute the byte offset of matrix columns
	element_type: Type,
}

impl FieldLayout {
	fn parse(ty: &Type) -> Result<Self, syn::Error> {
		if let Some(scalar) = scalar(ty) {
			return Ok(Self {
				scalar,
				components: 1,
				columns: 1,
				element_type: ty.clone(),
			});
		}

		let Type::Array(array) = ty else {
			return Err(unsupported_type(ty));
		};
		let outer_len = array_length(&array.len)?;

		if let Some(scalar) = scalar(&array.elem) {
			return Ok(Self {
				scalar,
				components: outer_len,
				columns: 1,
				element_type: ty.clone(),
			});
		}

		let Type::Array(inner) = array.elem.as_ref() else {
			return Err(unsupported_type(ty));
		};
		let Some(scalar) = scalar(&inner.elem) else {
			return Err(unsupported_type(ty));
		};

		Ok(Self {
			scalar,
			components: array_length(&inner.len)?,
			columns: outer_len,
			element_type: Type::Array(inner.clone()),
		})
	}
}

fn scalar(ty: &Type) -> Option<Scalar> {
	let Type::Path(path) = ty else {
		return None;
	};
	if path.qself.is_some() {
		return None;
	}
	let ident = path.path.get_ident()?.to_string();
	match ident.as_str() {
		"f32" => Some(Scalar::F32),
		"u32" => Some(Scalar::U32),
		"i32" => Some(Scalar::I32),
		_ => None,
	}
}

fn array_length(expr: &Expr) -> Result<usize, syn::Error> {
	let Expr::Lit(literal) = expr else {
		return Err(syn::Error::new_spanned(
			expr,
			"vertex array lengths must be integer literals",
		));
	};
	let Lit::Int(length) = &literal.lit else {
		return Err(syn::Error::new_spanned(
			expr,
			"vertex array lengths must be integer literals",
		));
	};
	length
		.base10_parse()
		.map_err(|_| syn::Error::new_spanned(expr, "vertex array lengths must be integer literals"))
}

fn format_tokens(scalar: Scalar, components: usize) -> Result<TokenStream, syn::Error> {
	let scalar_name = match scalar {
		Scalar::F32 => "Float32",
		Scalar::U32 => "Uint32",
		Scalar::I32 => "Sint32",
	};
	if !(1..=4).contains(&components) {
		return Err(syn::Error::new(
			proc_macro2::Span::call_site(),
			format!("unsupported vertex component count: {components}"),
		));
	}
	let suffix = if components == 1 {
		String::new()
	} else {
		format!("x{components}")
	};
	let format = syn::Ident::new(
		&format!("{scalar_name}{suffix}"),
		proc_macro2::Span::call_site(),
	);
	Ok(quote!(::wgpu::VertexFormat::#format))
}

fn unsupported_type(ty: &Type) -> syn::Error {
	syn::Error::new_spanned(
		ty,
		"unsupported vertex field type: expected f32/u32/i32, [T; 2..=4], or [[T; 2..=4]; 2..=4]",
	)
}
