//! Whether a shader runs on WebGL2, the least of what wgpu draws with: a test
//! says so on any machine, where a browser says it with a black picture.

use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{Binding, Handle, Module, Type, TypeInner};

/// Ok when every entry point of `source`, in WGSL, runs on WebGL2. Otherwise
/// the reasons, one a line.
///
/// It is translated as wgpu does it for a browser, and held to two things the
/// translation lets by: no shader reads a multisampled texture, and a stage
/// takes and passes on no more values than there are.
///
/// ```
/// # use vybe_core::floor;
/// let shader = "@fragment fn fs() -> @location(0) vec4f { return vec4f(1.0); }";
/// assert_eq!(floor::check(shader), Ok(()));
/// ```
pub fn check(source: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let mut over = lacks(&module);
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .map_err(|e| e.emit_to_string(source))?;
    let options = glsl::Options {
        version: glsl::Version::Embedded {
            version: 300,
            is_webgl: true,
        },
        ..Default::default()
    };
    for entry in &module.entry_points {
        let pipeline = glsl::PipelineOptions {
            shader_stage: entry.stage,
            entry_point: entry.name.clone(),
            multiview: None,
        };
        let mut out = String::new();
        let bounds = Default::default();
        if let Err(e) = glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, bounds)
            .and_then(|mut writer| writer.write())
        {
            over.push(format!("{}: {e}", entry.name));
        }
    }
    match over.is_empty() {
        true => Ok(()),
        false => Err(over.join("\n")),
    }
}

/// What the module asks for and WebGL2 has not, and the translation lets by.
fn lacks(module: &Module) -> Vec<String> {
    let mut over = Vec::new();
    for (_, global) in module.global_variables.iter() {
        if let TypeInner::Image { class, .. } = module.types[global.ty].inner
            && class.is_multisampled()
        {
            let name = global.name.as_deref().unwrap_or("a global");
            over.push(format!("{name}: a multisampled texture, read by a shader"));
        }
    }

    let limits = wgpu::Limits::downlevel_webgl2_defaults();
    for entry in &module.entry_points {
        let taken = entry.function.arguments.iter();
        let taken = taken.map(|argument| located(module, argument.ty, argument.binding.as_ref()));
        let taken: u32 = taken.sum();
        let passed = entry.function.result.as_ref();
        let passed = passed.map_or(0, |result| {
            located(module, result.ty, result.binding.as_ref())
        });
        let mut most = |what: &str, count: u32, most: u32| {
            if count > most {
                over.push(format!("{}: {count} {what}, over {most}", entry.name));
            }
        };
        let between = limits.max_inter_stage_shader_variables;
        match entry.stage {
            naga::ShaderStage::Vertex => {
                most("vertex attributes", taken, limits.max_vertex_attributes);
                most("values to the fragment", passed, between);
            }
            naga::ShaderStage::Fragment => {
                most("values from the vertex", taken, between);
                most("targets", passed, limits.max_color_attachments);
            }
            _ => {}
        }
    }
    over
}

/// How many `@location`s a value takes: its own, or those of its members.
fn located(module: &Module, ty: Handle<Type>, binding: Option<&Binding>) -> u32 {
    let one =
        |binding: Option<&Binding>| u32::from(matches!(binding, Some(Binding::Location { .. })));
    match &module.types[ty].inner {
        TypeInner::Struct { members, .. } if binding.is_none() => members
            .iter()
            .map(|member| one(member.binding.as_ref()))
            .sum(),
        _ => one(binding),
    }
}

#[cfg(test)]
mod tests {
    use super::check;

    fn refused(source: &str, why: &str) {
        let error = check(source).expect_err(why);
        assert!(error.contains(why), "{error}");
    }

    #[test]
    fn what_webgl2_lacks_is_named() {
        refused(
            "@group(0) @binding(0) var<storage, read> a: array<f32>;
             @fragment fn fs() -> @location(0) vec4f { return vec4f(a[0]); }",
            "BUFFER_STORAGE",
        );
        refused("@compute @workgroup_size(1) fn cs() {}", "cs:");
        refused(
            "@group(0) @binding(0) var many: texture_depth_multisampled_2d;
             @fragment fn fs() -> @location(0) vec4f {
                 return vec4f(textureLoad(many, vec2i(0), 0));
             }",
            "many: a multisampled texture",
        );
        refused(
            "@group(0) @binding(0) var depth: texture_depth_2d;
             fn far(from_: texture_depth_2d) -> f32 { return textureLoad(from_, vec2i(0), 0); }
             @fragment fn fs() -> @location(0) vec4f { return vec4f(far(depth)); }",
            "from depth textures",
        );
    }

    #[test]
    fn a_stage_passes_on_as_much_as_there_is() {
        let shader = |count: usize| {
            let fields: String = (0..count)
                .map(|i| format!("@location({i}) v{i}: vec4f,"))
                .collect();
            format!(
                "struct Out {{ @builtin(position) at: vec4f, {fields} }}
                 @vertex fn vs() -> Out {{ var out: Out; return out; }}"
            )
        };
        assert_eq!(check(&shader(15)), Ok(()));
        refused(&shader(16), "vs: 16 values to the fragment, over 15");
    }

    #[test]
    fn a_depth_that_is_sampled_runs() {
        let shader = "
            @group(0) @binding(0) var depth: texture_depth_2d;
            @group(0) @binding(1) var smp: sampler;
            @fragment fn fs() -> @location(0) vec4f {
                return vec4f(textureSampleLevel(depth, smp, vec2f(0.5), 0));
            }";
        assert_eq!(check(shader), Ok(()));
    }
}
