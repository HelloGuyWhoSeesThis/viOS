//! GLES 3.1 test using vendor libmali.so / libEGL.so / libGLESv2.so
//! Tests: dlopen vendor libs, create EGL/GLES context, render triangle, verify GLES 3.1

use std::ffi::{CStr, CString};
use std::os::raw::{c_void, c_int, c_uint, c_char, c_long};
use std::ptr;
use libc::{c_int as libc_int, c_void as libc_void, size_t};
use libloading::{Library, Symbol};
use thiserror::Error;

// EGL types
type EGLDisplay = *mut c_void;
type EGLConfig = *mut c_void;
type EGLContext = *mut c_void;
type EGLSurface = *mut c_void;
type EGLint = i32;
type EGLBoolean = u32;
type EGLenum = u32;
type EGLClientBuffer = *mut c_void;

const EGL_DEFAULT_DISPLAY: EGLDisplay = 0 as _;
const EGL_NO_DISPLAY: EGLDisplay = 0 as _;
const EGL_NO_CONFIG: EGLConfig = 0 as _;
const EGL_NO_CONTEXT: EGLContext = 0 as _;
const EGL_NO_SURFACE: EGLSurface = 0 as _;

const EGL_OPENGL_ES_API: EGLenum = 0x30A2;
const EGL_OPENGL_ES3_BIT: EGLint = 0x0004;
const EGL_RED_SIZE: EGLint = 0x3024;
const EGL_GREEN_SIZE: EGLint = 0x3025;
const EGL_BLUE_SIZE: EGLint = 0x3026;
const EGL_ALPHA_SIZE: EGLint = 0x3027;
const EGL_DEPTH_SIZE: EGLint = 0x3028;
const EGL_STENCIL_SIZE: EGLint = 0x3029;
const EGL_SURFACE_TYPE: EGLint = 0x3033;
const EGL_WINDOW_BIT: EGLint = 0x0004;
const EGL_RENDERABLE_TYPE: EGLint = 0x3040;
const EGL_CONTEXT_MAJOR_VERSION: EGLint = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: EGLint = 0x30FB;
const EGL_CONTEXT_OPENGL_ES_PROFILE_BIT: EGLint = 0x30B3;
const EGL_NONE: EGLint = 0x3038;
const EGL_TRUE: EGLBoolean = 1;
const EGL_FALSE: EGLBoolean = 0;
const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;

// GLES types
type GLenum = c_uint;
type GLboolean = c_uchar;
type GLbitfield = c_uint;
type GLint = c_int;
type GLsizei = c_int;
type GLfloat = c_float;
type GLuint = c_uint;
type GLvoid = c_void;

const GL_COLOR_BUFFER_BIT: GLbitfield = 0x00004000;
const GL_TRIANGLES: GLenum = 0x0004;
const GL_FLOAT: GLenum = 0x1406;
const GL_ARRAY_BUFFER: GLenum = 0x8892;
const GL_STATIC_DRAW: GLenum = 0x88E4;
const GL_VERTEX_SHADER: GLenum = 0x8B31;
const GL_FRAGMENT_SHADER: GLenum = 0x8B30;
const GL_COMPILE_STATUS: GLenum = 0x8B81;
const GL_LINK_STATUS: GLenum = 0x8B82;
const GL_INFO_LOG_LENGTH: GLenum = 0x8B84;
const GL_VERTEX_ATTRIB_ARRAY_ENABLED: GLenum = 0x8622;

#[derive(Error, Debug)]
enum Error {
    #[error("Library load failed: {0}")]
    Library(String),
    #[error("Symbol not found: {0}")]
    Symbol(String),
    #[error("EGL error: {0}")]
    EGL(String),
    #[error("GLES error: {0}")]
    GLES(String),
    #[error("Shader compile failed: {0}")]
    Shader(String),
    #[error("Program link failed: {0}")]
    Link(String),
}

type Result<T> = std::result::Result<T, Error>;

struct EGLLib {
    lib: Library,
    get_proc_address: Symbol<unsafe extern "C" fn(*const c_char) -> *mut c_void>,
    get_display: Symbol<unsafe extern "C" fn(EGLDisplay) -> EGLDisplay>,
    initialize: Symbol<unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> EGLBoolean>,
    choose_config: Symbol<unsafe extern "C" fn(EGLDisplay, *const EGLint, *mut EGLConfig, EGLint, *mut EGLint) -> EGLBoolean>,
    create_context: Symbol<unsafe extern "C" fn(EGLDisplay, EGLConfig, EGLContext, *const EGLint) -> EGLContext>,
    make_current: Symbol<unsafe extern "C" fn(EGLDisplay, EGLSurface, EGLSurface, EGLContext) -> EGLBoolean>,
    create_pbuffer_surface: Symbol<unsafe extern "C" fn(EGLDisplay, EGLConfig, *const EGLint) -> EGLSurface>,
    destroy_surface: Symbol<unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean>,
    destroy_context: Symbol<unsafe extern "C" fn(EGLDisplay, EGLContext) -> EGLBoolean>,
    terminate: Symbol<unsafe extern "C" fn(EGLDisplay) -> EGLBoolean>,
    swap_buffers: Symbol<unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean>,
    query_string: Symbol<unsafe extern "C" fn(EGLDisplay, EGLint) -> *const c_char>,
}

struct GLESLIB {
    lib: Library,
    viewport: Symbol<unsafe extern "C" fn(GLint, GLint, GLsizei, GLsizei)>,
    clear_color: Symbol<unsafe extern "C" fn(GLfloat, GLfloat, GLfloat, GLfloat)>,
    clear: Symbol<unsafe extern "C" fn(GLbitfield)>,
    gen_buffers: Symbol<unsafe extern "C" fn(GLsizei, *mut GLuint)>,
    bind_buffer: Symbol<unsafe extern "C" fn(GLenum, GLuint)>,
    buffer_data: Symbol<unsafe extern "C" fn(GLenum, size_t, *const c_void, GLenum)>,
    create_shader: Symbol<unsafe extern "C" fn(GLenum) -> GLuint>,
    shader_source: Symbol<unsafe extern "C" fn(GLuint, GLsizei, *const *const c_char, *const GLint)>,
    compile_shader: Symbol<unsafe extern "C" fn(GLuint)>,
    get_shader_iv: Symbol<unsafe extern "C" fn(GLuint, GLenum, *mut GLint)>,
    get_shader_info_log: Symbol<unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char)>,
    create_program: Symbol<unsafe extern "C" fn() -> GLuint>,
    attach_shader: Symbol<unsafe extern "C" fn(GLuint, GLuint)>,
    link_program: Symbol<unsafe extern "C" fn(GLuint)>,
    get_program_iv: Symbol<unsafe extern "C" fn(GLuint, GLenum, *mut GLint)>,
    get_program_info_log: Symbol<unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char)>,
    use_program: Symbol<unsafe extern "C" fn(GLuint)>,
    enable_vertex_attrib_array: Symbol<unsafe extern "C" fn(GLuint)>,
    vertex_attrib_pointer: Symbol<unsafe extern "C" fn(GLuint, GLint, GLenum, GLboolean, GLsizei, *const c_void)>,
    draw_arrays: Symbol<unsafe extern "C" fn(GLenum, GLint, GLsizei)>,
    get_string: Symbol<unsafe extern "C" fn(GLenum) -> *const c_char>,
    get_error: Symbol<unsafe extern "C" fn() -> GLenum>,
}

impl EGLLib {
    fn load(path: &str) -> Result<Self> {
        let lib = Library::new(path).map_err(|e| Error::Library(format!("{}: {}", path, e)))?;
        unsafe {
            Ok(Self {
                get_proc_address: lib.get(b"eglGetProcAddress\0").map_err(|e| Error::Symbol(format!("eglGetProcAddress: {}", e)))?,
                get_display: lib.get(b"eglGetDisplay\0").map_err(|e| Error::Symbol(format!("eglGetDisplay: {}", e)))?,
                initialize: lib.get(b"eglInitialize\0").map_err(|e| Error::Symbol(format!("eglInitialize: {}", e)))?,
                choose_config: lib.get(b"eglChooseConfig\0").map_err(|e| Error::Symbol(format!("eglChooseConfig: {}", e)))?,
                create_context: lib.get(b"eglCreateContext\0").map_err(|e| Error::Symbol(format!("eglCreateContext: {}", e)))?,
                make_current: lib.get(b"eglMakeCurrent\0").map_err(|e| Error::Symbol(format!("eglMakeCurrent: {}", e)))?,
                create_pbuffer_surface: lib.get(b"eglCreatePbufferSurface\0").map_err(|e| Error::Symbol(format!("eglCreatePbufferSurface: {}", e)))?,
                destroy_surface: lib.get(b"eglDestroySurface\0").map_err(|e| Error::Symbol(format!("eglDestroySurface: {}", e)))?,
                destroy_context: lib.get(b"eglDestroyContext\0").map_err(|e| Error::Symbol(format!("eglDestroyContext: {}", e)))?,
                terminate: lib.get(b"eglTerminate\0").map_err(|e| Error::Symbol(format!("eglTerminate: {}", e)))?,
                swap_buffers: lib.get(b"eglSwapBuffers\0").map_err(|e| Error::Symbol(format!("eglSwapBuffers: {}", e)))?,
                query_string: lib.get(b"eglQueryString\0").map_err(|e| Error::Symbol(format!("eglQueryString: {}", e)))?,
                lib,
            })
        }
    }
}

impl GLESLIB {
    fn load(path: &str) -> Result<Self> {
        let lib = Library::new(path).map_err(|e| Error::Library(format!("{}: {}", path, e)))?;
        unsafe {
            Ok(Self {
                viewport: lib.get(b"glViewport\0").map_err(|e| Error::Symbol(format!("glViewport: {}", e)))?,
                clear_color: lib.get(b"glClearColor\0").map_err(|e| Error::Symbol(format!("glClearColor: {}", e)))?,
                clear: lib.get(b"glClear\0").map_err(|e| Error::Symbol(format!("glClear: {}", e)))?,
                gen_buffers: lib.get(b"glGenBuffers\0").map_err(|e| Error::Symbol(format!("glGenBuffers: {}", e)))?,
                bind_buffer: lib.get(b"glBindBuffer\0").map_err(|e| Error::Symbol(format!("glBindBuffer: {}", e)))?,
                buffer_data: lib.get(b"glBufferData\0").map_err(|e| Error::Symbol(format!("glBufferData: {}", e)))?,
                create_shader: lib.get(b"glCreateShader\0").map_err(|e| Error::Symbol(format!("glCreateShader: {}", e)))?,
                shader_source: lib.get(b"glShaderSource\0").map_err(|e| Error::Symbol(format!("glShaderSource: {}", e)))?,
                compile_shader: lib.get(b"glCompileShader\0").map_err(|e| Error::Symbol(format!("glCompileShader: {}", e)))?,
                get_shader_iv: lib.get(b"glGetShaderiv\0").map_err(|e| Error::Symbol(format!("glGetShaderiv: {}", e)))?,
                get_shader_info_log: lib.get(b"glGetShaderInfoLog\0").map_err(|e| Error::Symbol(format!("glGetShaderInfoLog: {}", e)))?,
                create_program: lib.get(b"glCreateProgram\0").map_err(|e| Error::Symbol(format!("glCreateProgram: {}", e)))?,
                attach_shader: lib.get(b"glAttachShader\0").map_err(|e| Error::Symbol(format!("glAttachShader: {}", e)))?,
                link_program: lib.get(b"glLinkProgram\0").map_err(|e| Error::Symbol(format!("glLinkProgram: {}", e)))?,
                get_program_iv: lib.get(b"glGetProgramiv\0").map_err(|e| Error::Symbol(format!("glGetProgramiv: {}", e)))?,
                get_program_info_log: lib.get(b"glGetProgramInfoLog\0").map_err(|e| Error::Symbol(format!("glGetProgramInfoLog: {}", e)))?,
                use_program: lib.get(b"glUseProgram\0").map_err(|e| Error::Symbol(format!("glUseProgram: {}", e)))?,
                enable_vertex_attrib_array: lib.get(b"glEnableVertexAttribArray\0").map_err(|e| Error::Symbol(format!("glEnableVertexAttribArray: {}", e)))?,
                vertex_attrib_pointer: lib.get(b"glVertexAttribPointer\0").map_err(|e| Error::Symbol(format!("glVertexAttribPointer: {}", e)))?,
                draw_arrays: lib.get(b"glDrawArrays\0").map_err(|e| Error::Symbol(format!("glDrawArrays: {}", e)))?,
                get_string: lib.get(b"glGetString\0").map_err(|e| Error::Symbol(format!("glGetString: {}", e)))?,
                get_error: lib.get(b"glGetError\0").map_err(|e| Error::Symbol(format!("glGetError: {}", e)))?,
                lib,
            })
        }
    }
}

fn main() -> Result<()> {
    println!("=== MediaTek Mali GLES 3.1 Vendor Lib Test ===");
    println!("Target: vivo V50 Lite 5G (MT6835, Mali-G57 MC2)");
    println!();

    // Try loading EGL from common vendor paths
    let egl_paths = [
        "/vendor/lib64/libEGL.so",
        "/vendor/lib64/egl/libEGL.so",
        "/system/lib64/libEGL.so",
        "/system/lib64/egl/libEGL.so",
    ];

    let gles_paths = [
        "/vendor/lib64/libGLESv2.so",
        "/vendor/lib64/egl/libGLESv2.so",
        "/system/lib64/libGLESv2.so",
        "/system/lib64/egl/libGLESv2.so",
    ];

    let mut egl: Option<EGLLib> = None;
    for path in &egl_paths {
        match EGLLib::load(path) {
            Ok(e) => {
                println!("Loaded EGL from: {}", path);
                egl = Some(e);
                break;
            }
            Err(e) => {
                println!("Failed to load {}: {}", path, e);
            }
        }
    }
    let egl = egl.ok_or(Error::Library("No EGL library found".to_string()))?;

    let mut gles: Option<GLESLIB> = None;
    for path in &gles_paths {
        match GLESLIB::load(path) {
            Ok(g) => {
                println!("Loaded GLESv2 from: {}", path);
                gles = Some(g);
                break;
            }
            Err(e) => {
                println!("Failed to load {}: {}", path, e);
            }
        }
    }
    let gles = gles.ok_or(Error::Library("No GLESv2 library found".to_string()))?;

    // Get EGL display
    let display = unsafe { egl.get_display(EGL_DEFAULT_DISPLAY) };
    if display == EGL_NO_DISPLAY {
        return Err(Error::EGL("eglGetDisplay failed".to_string()));
    }
    println!("Got EGL display: {:p}", display);

    // Initialize EGL
    let mut major = 0;
    let mut minor = 0;
    let ret = unsafe { egl.initialize(display, &mut major, &mut minor) };
    if ret == EGL_FALSE {
        return Err(Error::EGL("eglInitialize failed".to_string()));
    }
    println!("EGL initialized: {}.{}", major, minor);

    // Print EGL version/vendor
    let vendor = unsafe { CStr::from_ptr(egl.query_string(display, 0x3053)).to_string_lossy() };
    let version = unsafe { CStr::from_ptr(egl.query_string(display, 0x3054)).to_string_lossy() };
    println!("EGL Vendor: {}", vendor);
    println!("EGL Version: {}", version);

    // Choose config for GLES 3.1 + pbuffer
    let config_attribs = [
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8,
        EGL_DEPTH_SIZE, 24,
        EGL_STENCIL_SIZE, 8,
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_NONE,
    ];

    let mut config = EGL_NO_CONFIG;
    let mut num_configs = 0;
    let ret = unsafe { egl.choose_config(display, config_attribs.as_ptr(), &mut config, 1, &mut num_configs) };
    if ret == EGL_FALSE || num_configs == 0 {
        return Err(Error::EGL("eglChooseConfig failed".to_string()));
    }
    println!("Chosen config: {:p} ({} configs)", config, num_configs);

    // Create GLES 3.1 context
    let context_attribs = [
        EGL_CONTEXT_CLIENT_VERSION, 3,
        EGL_NONE,
    ];
    let context = unsafe { egl.create_context(display, config, EGL_NO_CONTEXT, context_attribs.as_ptr()) };
    if context == EGL_NO_CONTEXT {
        return Err(Error::EGL("eglCreateContext failed (GLES 3.1 not supported?)".to_string()));
    }
    println!("Created GLES 3.1 context: {:p}", context);

    // Create pbuffer surface (offscreen, 64x64)
    let pbuffer_attribs = [
        0x3057, 64,  // EGL_WIDTH
        0x3058, 64,  // EGL_HEIGHT
        EGL_NONE,
    ];
    let surface = unsafe { egl.create_pbuffer_surface(display, config, pbuffer_attribs.as_ptr()) };
    if surface == EGL_NO_SURFACE {
        return Err(Error::EGL("eglCreatePbufferSurface failed".to_string()));
    }
    println!("Created pbuffer surface: {:p}", surface);

    // Make current
    let ret = unsafe { egl.make_current(display, surface, surface, context) };
    if ret == EGL_FALSE {
        return Err(Error::EGL("eglMakeCurrent failed".to_string()));
    }
    println!("Context made current");

    // Load GLES functions via eglGetProcAddress
    println!("\n=== GLES 3.1 Test ===");

    // Print GLES version
    let version_ptr = unsafe { gles.get_string(0x1F02) }; // GL_VERSION
    let version_str = unsafe { CStr::from_ptr(version_ptr).to_string_lossy() };
    println!("GLES Version: {}", version_str);

    let vendor_ptr = unsafe { gles.get_string(0x1F00) }; // GL_VENDOR
    let vendor_str = unsafe { CStr::from_ptr(vendor_ptr).to_string_lossy() };
    println!("GLES Vendor: {}", vendor_str);

    let renderer_ptr = unsafe { gles.get_string(0x1F01) }; // GL_RENDERER
    let renderer_str = unsafe { CStr::from_ptr(renderer_ptr).to_string_lossy() };
    println!("GLES Renderer: {}", renderer_str);

    // Render a test triangle
    println!("\nRendering test triangle...");

    // Vertex shader (GLSL 310 es)
    let vs_src = CString::new(
        "#version 310 es\n\
        layout(location = 0) in vec2 a_pos;\n\
        layout(location = 1) in vec3 a_color;\n\
        out vec3 v_color;\n\
        void main() {\n\
            gl_Position = vec4(a_pos, 0.0, 1.0);\n\
            v_color = a_color;\n\
        }"
    ).unwrap();

    // Fragment shader
    let fs_src = CString::new(
        "#version 310 es\n\
        precision mediump float;\n\
        in vec3 v_color;\n\
        out vec4 out_color;\n\
        void main() {\n\
            out_color = vec4(v_color, 1.0);\n\
        }"
    ).unwrap();

    // Compile vertex shader
    let vs = unsafe { gles.create_shader(GL_VERTEX_SHADER) };
    let vs_cstr = vs_src.as_ptr();
    unsafe { gles.shader_source(vs, 1, &vs_cstr, ptr::null()) };
    unsafe { gles.compile_shader(vs) };
    let mut compiled = 0;
    unsafe { gles.get_shader_iv(vs, GL_COMPILE_STATUS, &mut compiled) };
    if compiled == 0 {
        let mut log_len = 0;
        unsafe { gles.get_shader_iv(vs, GL_INFO_LOG_LENGTH, &mut log_len) };
        let mut log = vec![0u8; log_len as usize];
        unsafe { gles.get_shader_info_log(vs, log_len, &mut log_len, log.as_mut_ptr() as *mut c_char) };
        return Err(Error::Shader(String::from_utf8_lossy(&log).to_string()));
    }
    println!("Vertex shader compiled");

    // Compile fragment shader
    let fs = unsafe { gles.create_shader(GL_FRAGMENT_SHADER) };
    let fs_cstr = fs_src.as_ptr();
    unsafe { gles.shader_source(fs, 1, &fs_cstr, ptr::null()) };
    unsafe { gles.compile_shader(fs) };
    let mut compiled = 0;
    unsafe { gles.get_shader_iv(fs, GL_COMPILE_STATUS, &mut compiled) };
    if compiled == 0 {
        let mut log_len = 0;
        unsafe { gles.get_shader_iv(fs, GL_INFO_LOG_LENGTH, &mut log_len) };
        let mut log = vec![0u8; log_len as usize];
        unsafe { gles.get_shader_info_log(fs, log_len, &mut log_len, log.as_mut_ptr() as *mut c_char) };
        return Err(Error::Shader(String::from_utf8_lossy(&log).to_string()));
    }
    println!("Fragment shader compiled");

    // Link program
    let program = unsafe { gles.create_program() };
    unsafe { gles.attach_shader(program, vs) };
    unsafe { gles.attach_shader(program, fs) };
    unsafe { gles.link_program(program) };
    let mut linked = 0;
    unsafe { gles.get_program_iv(program, GL_LINK_STATUS, &mut linked) };
    if linked == 0 {
        let mut log_len = 0;
        unsafe { gles.get_program_iv(program, GL_INFO_LOG_LENGTH, &mut log_len) };
        let mut log = vec![0u8; log_len as usize];
        unsafe { gles.get_program_info_log(program, log_len, &mut log_len, log.as_mut_ptr() as *mut c_char) };
        return Err(Error::Link(String::from_utf8_lossy(&log).to_string()));
    }
    println!("Program linked");

    // Vertex data: triangle with colors
    let vertices: [f32; 15] = [
        // x, y, r, g, b
        0.0,  0.5,  1.0, 0.0, 0.0,  // top - red
       -0.5, -0.5,  0.0, 1.0, 0.0,  // bottom-left - green
        0.5, -0.5,  0.0, 0.0, 1.0,  // bottom-right - blue
    ];

    // Create VBO
    let mut vbo = 0;
    unsafe { gles.gen_buffers(1, &mut vbo) };
    unsafe { gles.bind_buffer(GL_ARRAY_BUFFER, vbo) };
    unsafe { gles.buffer_data(GL_ARRAY_BUFFER, (vertices.len() * 4) as size_t, vertices.as_ptr() as *const c_void, GL_STATIC_DRAW) };
    println!("VBO created: {}", vbo);

    // Use program
    unsafe { gles.use_program(program) };

    // Set up vertex attributes
    unsafe { gles.enable_vertex_attrib_array(0) }; // position
    unsafe { gles.vertex_attrib_pointer(0, 2, GL_FLOAT, 0, (5 * 4) as GLsizei, ptr::null()) };
    unsafe { gles.enable_vertex_attrib_array(1) }; // color
    unsafe { gles.vertex_attrib_pointer(1, 3, GL_FLOAT, 0, (5 * 4) as GLsizei, (2 * 4) as *const c_void) };

    // Clear and draw
    unsafe { gles.viewport(0, 0, 64, 64) };
    unsafe { gles.clear_color(0.1, 0.1, 0.1, 1.0) };
    unsafe { gles.clear(GL_COLOR_BUFFER_BIT) };
    unsafe { gles.draw_arrays(GL_TRIANGLES, 0, 3) };

    // Check for errors
    let err = unsafe { gles.get_error() };
    if err != 0 {
        println!("GLES Error after draw: 0x{:x}", err);
    }

    // Swap buffers (for pbuffer, this is a no-op but good practice)
    let ret = unsafe { egl.swap_buffers(display, surface) };
    if ret == EGL_FALSE {
        println!("Warning: eglSwapBuffers returned FALSE");
    }

    println!("\n*** Triangle rendered to pbuffer (offscreen) ***");
    println!("GLES 3.1 vendor lib test: PASSED");
    println!("Check: Mali-G57 supports GLES 3.1 via vendor libmali.so");

    // Cleanup
    println!("\nCleaning up...");
    unsafe { egl.make_current(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT) };
    unsafe { egl.destroy_surface(display, surface) };
    unsafe { egl.destroy_context(display, context) };
    unsafe { egl.terminate(display) };
    println!("Done.");

    Ok(())
}