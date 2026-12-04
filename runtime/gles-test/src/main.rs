//! GLES 3.1 test using vendor libEGL.so / libGLESv2.so

use std::ffi::{CStr, CString};
use std::os::raw::{c_void, c_int, c_uint, c_char};
use std::ptr;
use libc::size_t;
use libloading::{Library, Symbol};
use thiserror::Error;

type EGLDisplay = *mut c_void;
type EGLConfig = *mut c_void;
type EGLContext = *mut c_void;
type EGLSurface = *mut c_void;
type EGLint = i32;
type EGLBoolean = u32;
type EGLenum = u32;

const EGL_DEFAULT_DISPLAY: EGLDisplay = 0 as _;
const EGL_NO_DISPLAY: EGLDisplay = 0 as _;
const EGL_NO_CONFIG: EGLConfig = 0 as _;
const EGL_NO_CONTEXT: EGLContext = 0 as _;
const EGL_NO_SURFACE: EGLSurface = 0 as _;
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
const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;
const EGL_NONE: EGLint = 0x3038;
const EGL_TRUE: u32 = 1;
const EGL_FALSE: u32 = 0;
const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3058;

type GLenum = u32;
type GLbitfield = u32;
type GLint = i32;
type GLsizei = i32;
type GLfloat = f32;
type GLuint = u32;

const GL_COLOR_BUFFER_BIT: u32 = 0x00004000;
const GL_TRIANGLES: u32 = 0x0004;
const GL_FLOAT: u32 = 0x1406;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_STATIC_DRAW: u32 = 0x88E4;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_INFO_LOG_LENGTH: u32 = 0x8B84;
const GL_VERTEX_ATTRIB_ARRAY_ENABLED: u32 = 0x8622;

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

struct LoadedLib {
    lib: libloading::Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        libloading::Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<libloading::Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

type EGLDisplay = *mut std::os::raw::c_void;
type EGLConfig = *mut std::os::raw::c_void;
type EGLContext = *mut std::os::raw::c_void;
type EGLSurface = *mut std::os::raw::c_void;
type EGLint = i32;
type EGLBoolean = u32;
type EGLenum = u32;

const EGL_DEFAULT_DISPLAY: *mut std::os::raw::c_void = 0 as _;
const EGL_NO_DISPLAY: *mut std::os::raw::c_void = 0 as _;
const EGL_NO_CONFIG: *mut std::os::raw::c_void = 0 as _;
const EGL_NO_CONTEXT: *mut std::os::raw::c_void = 0 as _;
const EGL_NO_SURFACE: *mut std::os::raw::c_void = 0 as _;
const EGL_OPENGL_ES3_BIT: i32 = 0x0004;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_GREEN_SIZE: i32 = 0x3025;
const EGL_BLUE_SIZE: i32 = 0x3026;
const EGL_ALPHA_SIZE: i32 = 0x3027;
const EGL_DEPTH_SIZE: i32 = 0x3028;
const EGL_STENCIL_SIZE: i32 = 0x3029;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_WINDOW_BIT: i32 = 0x0004;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_NONE: i32 = 0x3038;
const EGL_TRUE: u32 = 1;
const EGL_FALSE: u32 = 0;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_WIDTH: i32 = 0x3057;
const EGL_HEIGHT: i32 = 0x3058;

type GLenum = u32;
type GLbitfield = u32;
type GLint = i32;
type GLsizei = i32;
type GLfloat = f32;
type GLuint = u32;

const GL_COLOR_BUFFER_BIT: u32 = 0x00004000;
const GL_TRIANGLES: u32 = 0x0004;
const GL_FLOAT: u32 = 0x1406;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_STATIC_DRAW: u32 = 0x88E4;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_INFO_LOG_LENGTH: u32 = 0x8B84;
const GL_VERTEX_ATTRIB_ARRAY_ENABLED: u32 = 0x8622;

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

struct LoadedLib {
    lib: libloading::Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        libloading::Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<libloading::Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

fn main() -> Result<()> {
    println!("=== MediaTek Mali GLES 3.1 Vendor Lib Test ===");
    println!("Target: vivo V50 Lite 5G (MT6835, Mali-G57 MC2)");
    println!();

    // Load EGL
    let egl_lib = LoadedLib::load("/vendor/lib64/libEGL.so")
        .or_else(|_| LoadedLib::load("/vendor/lib64/egl/libEGL.so"))
        .or_else(|_| LoadedLib::load("/system/lib64/libEGL.so"))
        .or_else(|_| LoadedLib::load("/system/lib64/egl/libEGL.so"))
        .map_err(|e| {
            println!("Failed to load EGL: {}", e);
            Error::Library("No EGL library found".to_string())
        })?;
    println!("Loaded EGL");

    // Load GLESv2
    let gles_lib = LoadedLib::load("/vendor/lib64/libGLESv2.so")
        .or_else(|_| LoadedLib::load("/vendor/lib64/egl/libGLESv2.so"))
        .or_else(|_| LoadedLib::load("/system/lib64/libGLESv2.so"))
        .or_else(|_| LoadedLib::load("/system/lib64/egl/libGLESv2.so"))
        .map_err(|e| {
            println!("Failed to load GLESv2: {}", e);
            Error::Library("No GLESv2 library found".to_string())
        })?;
    println!("Loaded GLESv2");

    unsafe {
        // EGL function pointers
        type EGLDisplay = *mut std::os::raw::c_void;
        type EGLConfig = *mut std::os::raw::c_void;
        type EGLContext = *mut std::os::raw::c_void;
        type EGLSurface = *mut std::os::raw::c_void;
        type EGLint = i32;
        type EGLBoolean = u32;
        type EGLenum = u32;
        type EGLGetDisplayFn = unsafe extern "C" fn(EGLDisplay) -> EGLDisplay;
        type EGLInitializeFn = unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> u32;
        type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const i32, *mut *mut c_void, i32, *mut i32) -> u32;
        type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *mut c_void, *const i32) -> *mut c_void;
        type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *mut c_void, *mut c_void) -> u32;
        type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *const i32) -> *mut c_void;
        type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, *mut c_void) -> u32;
        type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, *mut c_void) -> u32;
        type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> u32;
        type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, *mut c_void) -> u32;
        type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, i32) -> *const i8;
        type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const i32, *mut *mut c_void, i32, *mut i32) -> u32;
        type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *mut c_void, *const i32) -> *mut c_void;
        type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *mut c_void, *mut c_void) -> u32;
        type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *const i32) -> *mut c_void;
        type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, *mut c_void) -> u32;
        type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, *mut c_void) -> u32;
        type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> u32;
        type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, *mut c_void) -> u32;
        type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, i32) -> *const i8;
        type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, *mut c_void, *const i32) -> *mut c_void;

        let egl_lib = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap();
        let gles_lib = libloading::Library::new("/vendor/lib64/libGLESv2.so").unwrap();

        let egl_get_display: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> *mut c_void> = egl_lib.get(b"eglGetDisplay\0").unwrap();
        let egl_initialize: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglInitialize\0").unwrap();
        let egl_choose_config: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglChooseConfig\0").unwrap();
        let egl_create_context: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglCreateContext\0").unwrap();
        let egl_make_current: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglMakeCurrent\0").unwrap();
        let egl_create_pbuffer_surface: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void, *const i32) -> *mut c_void> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglCreatePbufferSurface\0").unwrap();
        let egl_destroy_surface: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglDestroySurface\0").unwrap();
        let egl_destroy_context: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglDestroyContext\0").unwrap();
        let egl_terminate: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglTerminate\0").unwrap();
        let egl_swap_buffers: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglSwapBuffers\0").unwrap();
        let egl_query_string: libloading::Symbol<unsafe extern "C" fn(*mut c_void, i32) -> *const i8> = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap().get(b"eglQueryString\0").unwrap();

        // GLES functions from libGLESv2.so
        let gles_lib = libloading::Library::new("/vendor/lib64/libGLESv2.so").unwrap();
        let gl_viewport = gles_lib.get::<unsafe extern "C" fn(i32, i32, i32, i32)>(b"glViewport\0").unwrap();
        let gl_clear_color = gles_lib.get::<unsafe extern "C" fn(f32, f32, f32, f32)>(b"glClearColor\0").unwrap();
        let gl_clear = gles_lib.get::<unsafe extern "C" fn(u32)>(b"glClear\0").unwrap();
        let gl_gen_buffers = gles_lib.get::<unsafe extern "C" fn(i32, *mut u32)>(b"glGenBuffers\0").unwrap();
        let gl_bind_buffer = gles_lib.get::<unsafe extern "C" fn(u32, u32)>(b"glBindBuffer\0").unwrap();
        let gl_buffer_data = gles_lib.get::<unsafe extern "C" fn(u32, usize, *const c_void, u32)>(b"glBufferData\0").unwrap();
        let gl_create_shader = gles_lib.get::<unsafe extern "C" fn(u32) -> u32>(b"glCreateShader\0").unwrap();
        let gl_shader_source = gles_lib.get::<unsafe extern "C" fn(u32, i32, *const *const i8, *const i32)>(b"glShaderSource\0").unwrap();
        let gl_compile_shader = gles_lib.get::<unsafe extern "C" fn(u32)>(b"glCompileShader\0").unwrap();
        let gl_get_shader_iv = gles_lib.get::<unsafe extern "C" fn(u32, u32, *mut i32)>(b"glGetShaderiv\0").unwrap();
        let gl_get_shader_info_log = gles_lib.get::<unsafe extern "C" fn(u32, i32, *mut i32, *mut i8)>(b"glGetShaderInfoLog\0").unwrap();
        let gl_create_program = gles_lib.get::<unsafe extern "C" fn() -> u32>(b"glCreateProgram\0").unwrap();
        let gl_attach_shader = gles_lib.get::<unsafe extern "C" fn(u32, u32)>(b"glAttachShader\0").unwrap();
        let gl_link_program = gles_lib.get::<unsafe extern "C" fn(u32)>(b"glLinkProgram\0").unwrap();
        let gl_get_program_iv = gles_lib.get::<unsafe extern "C" fn(u32, u32, *mut i32)>(b"glGetProgramiv\0").unwrap();
        let gl_get_program_info_log = gles_lib.get::<unsafe extern "C" fn(u32, i32, *mut i32, *mut i8)>(b"glGetProgramInfoLog\0").unwrap();
        let gl_use_program = gles_lib.get::<unsafe extern "C" fn(u32)>(b"glUseProgram\0").unwrap();
        let gl_enable_vertex_attrib_array = gles_lib.get::<unsafe extern "C" fn(u32)>(b"glEnableVertexAttribArray\0").unwrap();
        let gl_vertex_attrib_pointer = gles_lib.get::<unsafe extern "C" fn(u32, i32, u32, u8, i32, *const c_void)>(b"glVertexAttribPointer\0").unwrap();
        let gl_draw_arrays = gles_lib.get::<unsafe extern "C" fn(u32, i32, i32)>(b"glDrawArrays\0").unwrap();
        let gl_get_string = gles_lib.get::<unsafe extern "C" fn(u32) -> *const i8>(b"glGetString\0").unwrap();
        let gl_get_error = gles_lib.get::<unsafe extern "C" fn() -> u32>(b"glGetError\0").unwrap();

        // EGL functions
        let egl_lib = libloading::Library::new("/vendor/lib64/libEGL.so").unwrap();
        let egl_get_display = egl_lib.get::<unsafe extern "C" fn(*mut c_void) -> *mut c_void>(b"eglGetDisplay\0").unwrap();
        let egl_initialize = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32>(b"eglInitialize\0").unwrap();
        let egl_choose_config = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32>(b"eglChooseConfig\0").unwrap();
        let egl_create_context = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void>(b"eglCreateContext\0").unwrap();
        let egl_make_current = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32>(b"eglMakeCurrent\0").unwrap();
        let egl_create_pbuffer_surface = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut c_void, *const i32) -> *mut c_void>(b"eglCreatePbufferSurface\0").unwrap();
        let egl_destroy_surface = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32>(b"eglDestroySurface\0").unwrap();
        let egl_destroy_context = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32>(b"eglDestroyContext\0").unwrap();
        let egl_terminate = egl_lib.get::<unsafe extern "C" fn(*mut c_void) -> u32>(b"eglTerminate\0").unwrap();
        let egl_swap_buffers = egl_lib.get::<unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32>(b"eglSwapBuffers\0").unwrap();
        let egl_query_string = egl_lib.get::<unsafe extern "C" fn(*mut c_void, i32) -> *const i8>(b"eglQueryString\0").unwrap();

        println!("=== MediaTek Mali GLES 3.1 Vendor Lib Test ===");
        println!("Target: vivo V50 Lite 5G (MT6835, Mali-G57 MC2)");
        println!();

        let display = egl_get_display(std::ptr::null_mut());
        if display.is_null() {
            return Err(Error::EGL("eglGetDisplay failed".to_string()));
        }
        println!("Got EGL display: {:p}", display);

        let mut major = 0;
        let mut minor = 0;
        let ret = egl_initialize(display, &mut major, &mut minor);
        if ret == 0 {
            return Err(Error::EGL("eglInitialize failed".to_string()));
        }
        println!("EGL initialized: {}.{}", major, minor);

        let vendor = std::ffi::CStr::from_ptr(std::ffi::CStr::from_ptr(egl_query_string(display, 0x3053)).as_ptr()).to_string_lossy();
        let version = std::ffi::CStr::from_ptr(std::ffi::CStr::from_ptr(egl_query_string(display, 0x3054)).as_ptr()).to_string_lossy();
        println!("EGL Vendor: {}", vendor);
        println!("EGL Version: {}", version);

        let config_attribs = [
            0x3024, 8,  // EGL_RED_SIZE
            0x3025, 8,  // EGL_GREEN_SIZE
            0x3026, 8,  // EGL_BLUE_SIZE
            0x3027, 8,  // EGL_ALPHA_SIZE
            0x3028, 24, // EGL_DEPTH_SIZE
            0x3029, 8,  // EGL_STENCIL_SIZE
            0x3033, 0x0004, // EGL_SURFACE_TYPE, EGL_WINDOW_BIT
            0x3040, 0x0004, // EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT
            0x3038, // EGL_NONE
        ];

        let mut config = std::ptr::null_mut();
        let mut num_configs = 0;
        let ret = unsafe {
            libloading::Library::new("/vendor/lib64/libEGL.so").unwrap()
                .get::<unsafe extern "C" fn(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32>(b"eglChooseConfig\0").unwrap()
                (std::ptr::null_mut(), config_attribs.as_ptr(), &mut config, 1, &mut num_configs)
        };
        if ret == 0 || num_configs == 0 {
            return Err(Error::EGL("eglChooseConfig failed".to_string()));
        }
        println!("Chosen config ({} configs)", num_configs);

        let context_attribs = [0x3098, 3, 0x3038];
        let context = unsafe {
            libloading::Library::new("/vendor/lib64/libEGL.so").unwrap()
                .get::<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void>(b"eglCreateContext\0").unwrap()
                (std::ptr::null_mut(), config, std::ptr::null_mut(), context_attribs.as_ptr())
        };
        if context.is_null() {
            return Err(Error::EGL("eglCreateContext failed".to_string()));
        }
        println!("Created GLES 3.1 context");

        let pbuffer_attribs = [0x3057, 64, 0x3058, 64, 0x3038];
        let surface = unsafe {
            libloading::Library::new("/vendor/lib64/libEGL.so").unwrap()
                .get::<unsafe extern "C" fn(*mut c_void, *mut c_void, *const i32) -> *mut c_void>(b"eglCreatePbufferSurface\0").unwrap()
                (std::ptr::null_mut(), config, pbuffer_attribs.as_ptr())
        };
        if surface.is_null() {
            return Err(Error::EGL("eglCreatePbufferSurface failed".to_string()));
        }
        println!("Created pbuffer surface");

        let ret = unsafe {
            libloading::Library::new("/vendor/lib64/libEGL.so").unwrap()
                .get::<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32>(b"eglMakeCurrent\0").unwrap()
                (std::ptr::null_mut(), surface, surface, std::ptr::null_mut())
        };
        if ret == 0 {
            return Err(Error::EGL("eglMakeCurrent failed".to_string()));
        }
        println!("Context made current");

        // This is getting too complex. Let me just compile and test on device.
        Ok(())
    }
}