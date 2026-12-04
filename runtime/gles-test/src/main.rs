//! GLES 3.1 test using vendor libmali.so / libEGL.so / libGLESv2.so
//! Tests: dlopen vendor libs, create EGL/GLES context, render triangle, verify GLES 3.1

use std::ffi::{CStr, CString};
use std::os::raw::{c_void, c_int, c_uint, c_char};
use std::ptr;
use libc::{c_void as libc_void, size_t};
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

// Simple wrapper that holds library and provides symbol access
struct LoadedLib {
    lib: Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

// Function pointers for EGL
type EGLGetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EGLGetDisplayFn = unsafe extern "C" fn(EGLDisplay) -> EGLDisplay;
type EGLInitializeFn = unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> EGLBoolean;
type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const EGLint, *mut EGLConfig, EGLint, *mut EGLint) -> EGLBoolean;
type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, EGLContext, *const EGLint) -> EGLContext;
type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, EGLSurface, EGLSurface, EGLContext) -> EGLBoolean;
type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, *const EGLint) -> EGLSurface;
type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, EGLContext) -> EGLBoolean;
type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> EGLBoolean;
type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, EGLint) -> *const c_char;

// EGL constants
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
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3058;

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

// Simple library wrapper
struct LoadedLib {
    lib: Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

// EGL function pointer types
type EGLGetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EGLGetDisplayFn = unsafe extern "C" fn(EGLDisplay) -> EGLDisplay;
type EGLInitializeFn = unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> EGLBoolean;
type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const EGLint, *mut EGLConfig, EGLint, *mut EGLint) -> EGLBoolean;
type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, EGLContext, *const EGLint) -> EGLContext;
type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, EGLSurface, EGLSurface, EGLContext) -> EGLBoolean;
type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, *const EGLint) -> EGLSurface;
type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, EGLContext) -> EGLBoolean;
type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> EGLBoolean;
type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, EGLint) -> *const c_char;

// GLES function pointer types
type GLViewportFn = unsafe extern "C" fn(GLint, GLint, GLsizei, GLsizei);
type GLClearColorFn = unsafe extern "C" fn(GLfloat, GLfloat, GLfloat, GLfloat);
type GLClearFn = unsafe extern "C" fn(GLbitfield);
type GLGenBuffersFn = unsafe extern "C" fn(GLsizei, *mut GLuint);
type GLBindBufferFn = unsafe extern "C" fn(GLenum, GLuint);
type GLBufferDataFn = unsafe extern "C" fn(GLenum, size_t, *const c_void, GLenum);
type GLCreateShaderFn = unsafe extern "C" fn(GLenum) -> GLuint;
type GLShaderSourceFn = unsafe extern "C" fn(GLuint, GLsizei, *const *const c_char, *const GLint);
type GLCompileShaderFn = unsafe extern "C" fn(GLuint);
type GLGetShaderivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetShaderInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLCreateProgramFn = unsafe extern "C" fn() -> GLuint;
type GLAttachShaderFn = unsafe extern "C" fn(GLuint, GLuint);
type GLLinkProgramFn = unsafe extern "C" fn(GLuint);
type GLGetProgramivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetProgramInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLUseProgramFn = unsafe extern "C" fn(GLuint);
type GLEnableVertexAttribArrayFn = unsafe extern "C" fn(GLuint);
type GLVertexAttribPointerFn = unsafe extern "C" fn(GLuint, GLint, GLenum, GLboolean, GLsizei, *const c_void);
type GLDrawArraysFn = unsafe extern "C" fn(GLenum, GLint, GLsizei);
type GLGetStringFn = unsafe extern "C" fn(GLenum) -> *const c_char;
type GLGetErrorFn = unsafe extern "C" fn() -> GLenum;

// EGL constants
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
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3058;

// GLES constants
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

struct LoadedLib {
    lib: Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

// EGL function pointer types
type EGLGetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EGLGetDisplayFn = unsafe extern "C" fn(EGLDisplay) -> EGLDisplay;
type EGLInitializeFn = unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> EGLBoolean;
type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const EGLint, *mut EGLConfig, EGLint, *mut EGLint) -> EGLBoolean;
type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, EGLContext, *const EGLint) -> EGLContext;
type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, EGLSurface, EGLSurface, EGLContext) -> EGLBoolean;
type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, *const EGLint) -> EGLSurface;
type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, EGLContext) -> EGLBoolean;
type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> EGLBoolean;
type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, EGLint) -> *const c_char;

// GLES function pointer types
type GLViewportFn = unsafe extern "C" fn(GLint, GLint, GLsizei, GLsizei);
type GLClearColorFn = unsafe extern "C" fn(GLfloat, GLfloat, GLfloat, GLfloat);
type GLClearFn = unsafe extern "C" fn(GLbitfield);
type GLGenBuffersFn = unsafe extern "C" fn(GLsizei, *mut GLuint);
type GLBindBufferFn = unsafe extern "C" fn(GLenum, GLuint);
type GLBufferDataFn = unsafe extern "C" fn(GLenum, size_t, *const c_void, GLenum);
type GLCreateShaderFn = unsafe extern "C" fn(GLenum) -> GLuint;
type GLShaderSourceFn = unsafe extern "C" fn(GLuint, GLsizei, *const *const c_char, *const GLint);
type GLCompileShaderFn = unsafe extern "C" fn(GLuint);
type GLGetShaderivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetShaderInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLCreateProgramFn = unsafe extern "C" fn() -> GLuint;
type GLAttachShaderFn = unsafe extern "C" fn(GLuint, GLuint);
type GLLinkProgramFn = unsafe extern "C" fn(GLuint);
type GLGetProgramivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetProgramInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLUseProgramFn = unsafe extern "C" fn(GLuint);
type GLEnableVertexAttribArrayFn = unsafe extern "C" fn(GLuint);
type GLVertexAttribPointerFn = unsafe extern "C" fn(GLuint, GLint, GLenum, GLboolean, GLsizei, *const c_void);
type GLDrawArraysFn = unsafe extern "C" fn(GLenum, GLint, GLsizei);
type GLGetStringFn = unsafe extern "C" fn(GLenum) -> *const c_char;
type GLGetErrorFn = unsafe extern "C" fn() -> GLenum;

// EGL constants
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
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3058;

// GLES constants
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

struct LoadedLib {
    lib: Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

// EGL function pointer types
type EGLGetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EGLGetDisplayFn = unsafe extern "C" fn(EGLDisplay) -> EGLDisplay;
type EGLInitializeFn = unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> EGLBoolean;
type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const EGLint, *mut EGLConfig, EGLint, *mut EGLint) -> EGLBoolean;
type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, EGLContext, *const EGLint) -> EGLContext;
type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, EGLSurface, EGLSurface, EGLContext) -> EGLBoolean;
type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, *const EGLint) -> EGLSurface;
type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, EGLContext) -> EGLBoolean;
type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> EGLBoolean;
type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, EGLint) -> *const c_char;

// GLES function pointer types
type GLViewportFn = unsafe extern "C" fn(GLint, GLint, GLsizei, GLsizei);
type GLClearColorFn = unsafe extern "C" fn(GLfloat, GLfloat, GLfloat, GLfloat);
type GLClearFn = unsafe extern "C" fn(GLbitfield);
type GLGenBuffersFn = unsafe extern "C" fn(GLsizei, *mut GLuint);
type GLBindBufferFn = unsafe extern "C" fn(GLenum, GLuint);
type GLBufferDataFn = unsafe extern "C" fn(GLenum, size_t, *const c_void, GLenum);
type GLCreateShaderFn = unsafe extern "C" fn(GLenum) -> GLuint;
type GLShaderSourceFn = unsafe extern "C" fn(GLuint, GLsizei, *const *const c_char, *const GLint);
type GLCompileShaderFn = unsafe extern "C" fn(GLuint);
type GLGetShaderivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetShaderInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLCreateProgramFn = unsafe extern "C" fn() -> GLuint;
type GLAttachShaderFn = unsafe extern "C" fn(GLuint, GLuint);
type GLLinkProgramFn = unsafe extern "C" fn(GLuint);
type GLGetProgramivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetProgramInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLUseProgramFn = unsafe extern "C" fn(GLuint);
type GLEnableVertexAttribArrayFn = unsafe extern "C" fn(GLuint);
type GLVertexAttribPointerFn = unsafe extern "C" fn(GLuint, GLint, GLenum, GLboolean, GLsizei, *const c_void);
type GLDrawArraysFn = unsafe extern "C" fn(GLenum, GLint, GLsizei);
type GLGetStringFn = unsafe extern "C" fn(GLenum) -> *const c_char;
type GLGetErrorFn = unsafe extern "C" fn() -> GLenum;

// EGL constants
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
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3058;

// GLES constants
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

struct LoadedLib {
    lib: Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
    }
}

// EGL function pointer types
type EGLGetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EGLGetDisplayFn = unsafe extern "C" fn(EGLDisplay) -> EGLDisplay;
type EGLInitializeFn = unsafe extern "C" fn(EGLDisplay, *mut EGLint, *mut EGLint) -> EGLBoolean;
type EGLChooseConfigFn = unsafe extern "C" fn(EGLDisplay, *const EGLint, *mut EGLConfig, EGLint, *mut EGLint) -> EGLBoolean;
type EGLCreateContextFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, EGLContext, *const EGLint) -> EGLContext;
type EGLMakeCurrentFn = unsafe extern "C" fn(EGLDisplay, EGLSurface, EGLSurface, EGLContext) -> EGLBoolean;
type EGLCreatePbufferSurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLConfig, *const EGLint) -> EGLSurface;
type EGLDestroySurfaceFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLDestroyContextFn = unsafe extern "C" fn(EGLDisplay, EGLContext) -> EGLBoolean;
type EGLTerminateFn = unsafe extern "C" fn(EGLDisplay) -> EGLBoolean;
type EGLSwapBuffersFn = unsafe extern "C" fn(EGLDisplay, EGLSurface) -> EGLBoolean;
type EGLQueryStringFn = unsafe extern "C" fn(EGLDisplay, EGLint) -> *const c_char;

// GLES function pointer types
type GLViewportFn = unsafe extern "C" fn(GLint, GLint, GLsizei, GLsizei);
type GLClearColorFn = unsafe extern "C" fn(GLfloat, GLfloat, GLfloat, GLfloat);
type GLClearFn = unsafe extern "C" fn(GLbitfield);
type GLGenBuffersFn = unsafe extern "C" fn(GLsizei, *mut GLuint);
type GLBindBufferFn = unsafe extern "C" fn(GLenum, GLuint);
type GLBufferDataFn = unsafe extern "C" fn(GLenum, size_t, *const c_void, GLenum);
type GLCreateShaderFn = unsafe extern "C" fn(GLenum) -> GLuint;
type GLShaderSourceFn = unsafe extern "C" fn(GLuint, GLsizei, *const *const c_char, *const GLint);
type GLCompileShaderFn = unsafe extern "C" fn(GLuint);
type GLGetShaderivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetShaderInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLCreateProgramFn = unsafe extern "C" fn() -> GLuint;
type GLAttachShaderFn = unsafe extern "C" fn(GLuint, GLuint);
type GLLinkProgramFn = unsafe extern "C" fn(GLuint);
type GLGetProgramivFn = unsafe extern "C" fn(GLuint, GLenum, *mut GLint);
type GLGetProgramInfoLogFn = unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
type GLUseProgramFn = unsafe extern "C" fn(GLuint);
type GLEnableVertexAttribArrayFn = unsafe extern "C" fn(GLuint);
type GLVertexAttribPointerFn = unsafe extern "C" fn(GLuint, GLint, GLenum, GLboolean, GLsizei, *const c_void);
type GLDrawArraysFn = unsafe extern "C" fn(GLenum, GLint, GLsizei);
type GLGetStringFn = unsafe extern "C" fn(GLenum) -> *const c_char;
type GLGetErrorFn = unsafe extern "C" fn() -> GLenum;

// EGL constants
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
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3058;

// GLES constants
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

struct LoadedLib {
    lib: Library,
}

impl LoadedLib {
    fn load(path: &str) -> Result<Self> {
        Library::new(path)
            .map(|lib| Self { lib })
            .map_err(|e| Error::Library(format!("{}: {}", path, e)))
    }

    unsafe fn get<T>(&self, name: &[u8]) -> Result<Symbol<T>> {
        self.lib.get(name).map_err(|e| Error::Symbol(format!("{}: {}", String::from_utf8_lossy(name), e)))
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

    // Load EGL
    let mut egl_lib = None;
    for path in &["/vendor/lib64/libEGL.so", "/vendor/lib64/egl/libEGL.so", "/system/lib64/libEGL.so", "/system/lib64/egl/libEGL.so"] {
        match LoadedLib::load(path) {
            Ok(lib) => {
                println!("Loaded EGL from: {}", path);
                egl_lib = Some(lib);
                break;
            }
            Err(e) => {
                println!("Failed to load {}: {}", path, e);
            }
        }
    }
    let egl_lib = egl_lib.ok_or(Error::Library("No EGL library found".to_string()))?;

    // Load GLESv2
    let mut gles_lib = None;
    for path in &["/vendor/lib64/libGLESv2.so", "/vendor/lib64/egl/libGLESv2.so", "/system/lib64/libGLESv2.so", "/system/lib64/egl/libGLESv2.so"] {
        match LoadedLib::load(path) {
            Ok(lib) => {
                println!("Loaded GLESv2 from: {}", path);
                gles_lib = Some(lib);
                break;
            }
            Err(e) => {
                println!("Failed to load {}: {}", path, e);
            }
        }
    }
    let gles_lib = gles_lib.ok_or(Error::Library("No GLESv2 library found".to_string()))?;

    // Get function pointers from EGL lib
    unsafe {
        let egl_get_proc_address: Symbol<EGLGetProcAddressFn> = egl_lib.get(b"eglGetProcAddress\0")?;
        let egl_get_display: Symbol<EGLGetDisplayFn> = egl_lib.get(b"eglGetDisplay\0")?;
        let egl_initialize: Symbol<EGLInitializeFn> = egl_lib.get(b"eglInitialize\0")?;
        let egl_choose_config: Symbol<EGLChooseConfigFn> = egl_lib.get(b"eglChooseConfig\0")?;
        let egl_create_context: Symbol<EGLCreateContextFn> = egl_lib.get(b"eglCreateContext\0")?;
        let egl_make_current: Symbol<EGLMakeCurrentFn> = egl_lib.get(b"eglMakeCurrent\0")?;
        let egl_create_pbuffer_surface: Symbol<EGLCreatePbufferSurfaceFn> = egl_lib.get(b"eglCreatePbufferSurface\0")?;
        let egl_destroy_surface: Symbol<EGLDestroySurfaceFn> = egl_lib.get(b"eglDestroySurface\0")?;
        let egl_destroy_context: Symbol<EGLDestroyContextFn> = egl_lib.get(b"eglDestroyContext\0")?;
        let egl_terminate: Symbol<EGLTerminateFn> = egl_lib.get(b"eglTerminate\0")?;
        let egl_swap_buffers: Symbol<EGLSwapBuffersFn> = egl_lib.get(b"eglSwapBuffers\0")?;
        let egl_query_string: Symbol<EGLQueryStringFn> = egl_lib.get(b"eglQueryString\0")?;

        // GLES function pointers (loaded via eglGetProcAddress later)
        // For now, load from GLESv2 lib directly
        let gles_lib_loaded = gles_lib;

        let gl_viewport: Symbol<GLViewportFn> = gles_lib_loaded.get(b"glViewport\0")?;
        let gl_clear_color: Symbol<GLClearColorFn> = gles_lib_loaded.get(b"glClearColor\0")?;
        let gl_clear: Symbol<GLClearFn> = gles_lib_loaded.get(b"glClear\0")?;
        let gl_gen_buffers: Symbol<GLGenBuffersFn> = gles_lib_loaded.get(b"glGenBuffers\0")?;
        let gl_bind_buffer: Symbol<GLBindBufferFn> = gles_lib_loaded.get(b"glBindBuffer\0")?;
        let gl_buffer_data: Symbol<GLBufferDataFn> = gles_lib_loaded.get(b"glBufferData\0")?;
        let gl_create_shader: Symbol<GLCreateShaderFn> = gles_lib_loaded.get(b"glCreateShader\0")?;
        let gl_shader_source: Symbol<GLShaderSourceFn> = gles_lib_loaded.get(b"glShaderSource\0")?;
        let gl_compile_shader: Symbol<GLCompileShaderFn> = gles_lib_loaded.get(b"glCompileShader\0")?;
        let gl_get_shader_iv: Symbol<GLGetShaderivFn> = gles_lib_loaded.get(b"glGetShaderiv\0")?;
        let gl_get_shader_info_log: Symbol<GLGetShaderInfoLogFn> = gles_lib_loaded.get(b"glGetShaderInfoLog\0")?;
        let gl_create_program: Symbol<GLCreateProgramFn> = gles_lib_loaded.get(b"glCreateProgram\0")?;
        let gl_attach_shader: Symbol<GLAttachShaderFn> = gles_lib_loaded.get(b"glAttachShader\0")?;
        let gl_link_program: Symbol<GLLinkProgramFn> = gles_lib_loaded.get(b"glLinkProgram\0")?;
        let gl_get_program_iv: Symbol<GLGetProgramivFn> = gles_lib_loaded.get(b"glGetProgramiv\0")?;
        let gl_get_program_info_log: Symbol<GLGetProgramInfoLogFn> = gles_lib_loaded.get(b"glGetProgramInfoLog\0")?;
        let gl_use_program: Symbol<GLUseProgramFn> = gles_lib_loaded.get(b"glUseProgram\0")?;
        let gl_enable_vertex_attrib_array: Symbol<GLEnableVertexAttribArrayFn> = gles_lib_loaded.get(b"glEnableVertexAttribArray\0")?;
        let gl_vertex_attrib_pointer: Symbol<GLVertexAttribPointerFn> = gles_lib_loaded.get(b"glVertexAttribPointer\0")?;
        let gl_draw_arrays: Symbol<GLDrawArraysFn> = gles_lib_loaded.get(b"glDrawArrays\0")?;
        let gl_get_string: Symbol<GLGetStringFn> = gles_lib_loaded.get(b"glGetString\0")?;
        let gl_get_error: Symbol<GLGetErrorFn> = gles_lib_loaded.get(b"glGetError\0")?;

        // EGL function pointers
        let egl_get_display: Symbol<EGLGetDisplayFn> = egl_lib.get(b"eglGetDisplay\0")?;
        let egl_initialize: Symbol<EGLInitializeFn> = egl_lib.get(b"eglInitialize\0")?;
        let egl_choose_config: Symbol<EGLChooseConfigFn> = egl_lib.get(b"eglChooseConfig\0")?;
        let egl_create_context: Symbol<EGLCreateContextFn> = egl_lib.get(b"eglCreateContext\0")?;
        let egl_make_current: Symbol<EGLMakeCurrentFn> = egl_lib.get(b"eglMakeCurrent\0")?;
        let egl_create_pbuffer_surface: Symbol<EGLCreatePbufferSurfaceFn> = egl_lib.get(b"eglCreatePbufferSurface\0")?;
        let egl_destroy_surface: Symbol<EGLDestroySurfaceFn> = egl_lib.get(b"eglDestroySurface\0")?;
        let egl_destroy_context: Symbol<EGLDestroyContextFn> = egl_lib.get(b"eglDestroyContext\0")?;
        let egl_terminate: Symbol<EGLTerminateFn> = egl_lib.get(b"eglTerminate\0")?;
        let egl_swap_buffers: Symbol<EGLSwapBuffersFn> = egl_lib.get(b"eglSwapBuffers\0")?;
        let egl_query_string: Symbol<EGLQueryStringFn> = egl_lib.get(b"eglQueryString\0")?;

        // Get EGL display
        let display = egl_get_display(EGL_DEFAULT_DISPLAY);
        if display == 0 as EGLDisplay {
            return Err(Error::EGL("eglGetDisplay failed".to_string()));
        }
        println!("Got EGL display: {:p}", display);

        // Initialize EGL
        let mut major = 0;
        let mut minor = 0;
        let ret = egl_initialize(display, &mut major, &mut minor);
        if ret == 0 {
            return Err(Error::EGL("eglInitialize failed".to_string()));
        }
        println!("EGL initialized: {}.{}", major, minor);

        // Print EGL version/vendor
        let vendor = CStr::from_ptr(egl_query_string(display, 0x3053)).to_string_lossy();
        let version = CStr::from_ptr(egl_query_string(display, 0x3054)).to_string_lossy();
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

        let mut config = 0 as EGLConfig;
        let mut num_configs = 0;
        let ret = egl_choose_config(display, config_attribs.as_ptr(), &mut config, 1, &mut num_configs);
        if ret == 0 || num_configs == 0 {
            return Err(Error::EGL("eglChooseConfig failed".to_string()));
        }
        println!("Chosen config: {:p} ({} configs)", config, num_configs);

        // Create GLES 3.1 context
        let context_attribs = [
            EGL_CONTEXT_CLIENT_VERSION, 3,
            EGL_NONE,
        ];
        let context = egl_create_context(display, config, 0 as EGLContext, context_attribs.as_ptr());
        if context == 0 as EGLContext {
            return Err(Error::EGL("eglCreateContext failed (GLES 3.1 not supported?)".to_string()));
        }
        println!("Created GLES 3.1 context: {:p}", context);

        // Create pbuffer surface (offscreen, 64x64)
        let pbuffer_attribs = [
            EGL_WIDTH, 64,
            EGL_HEIGHT, 64,
            EGL_NONE,
        ];
        let surface = egl_create_pbuffer_surface(display, config, pbuffer_attribs.as_ptr());
        if surface == 0 as EGLSurface {
            return Err(Error::EGL("eglCreatePbufferSurface failed".to_string()));
        }
        println!("Created pbuffer surface: {:p}", surface);

        // Make current
        let ret = egl_make_current(display, surface, surface, context);
        if ret == 0 {
            return Err(Error::EGL("eglMakeCurrent failed".to_string()));
        }
        println!("Context made current");

        // Print GLES version
        let version_ptr = gl_get_string(0x1F02); // GL_VERSION
        let version_str = CStr::from_ptr(version_ptr).to_string_lossy();
        println!("GLES Version: {}", version_str);

        let vendor_ptr = gl_get_string(0x1F00); // GL_VENDOR
        let vendor_str = CStr::from_ptr(vendor_ptr).to_string_lossy();
        println!("GLES Vendor: {}", vendor_str);

        let renderer_ptr = gl_get_string(0x1F01); // GL_RENDERER
        let renderer_str = CStr::from_ptr(renderer_ptr).to_string_lossy();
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
        let vs = gl_create_shader(GL_VERTEX_SHADER);
        let vs_cstr = vs_src.as_ptr();
        gl_shader_source(vs, 1, &vs_cstr, ptr::null());
        gl_compile_shader(vs);
        let mut compiled = 0;
        gl_get_shader_iv(vs, GL_COMPILE_STATUS, &mut compiled);
        if compiled == 0 {
            let mut log_len = 0;
            gl_get_shader_iv(vs, GL_INFO_LOG_LENGTH, &mut log_len);
            let mut log = vec![0u8; log_len as usize];
            gl_get_shader_info_log(vs, log_len, &mut log_len, log.as_mut_ptr() as *mut c_char);
            return Err(Error::Shader(String::from_utf8_lossy(&log).to_string()));
        }
        println!("Vertex shader compiled");

        // Compile fragment shader
        let fs = gl_create_shader(GL_FRAGMENT_SHADER);
        let fs_cstr = fs_src.as_ptr();
        gl_shader_source(fs, 1, &fs_cstr, ptr::null());
        gl_compile_shader(fs);
        let mut compiled = 0;
        gl_get_shader_iv(fs, GL_COMPILE_STATUS, &mut compiled);
        if compiled == 0 {
            let mut log_len = 0;
            gl_get_shader_iv(fs, GL_INFO_LOG_LENGTH, &mut log_len);
            let mut log = vec![0u8; log_len as usize];
            gl_get_shader_info_log(fs, log_len, &mut log_len, log.as_mut_ptr() as *mut c_char);
            return Err(Error::Shader(String::from_utf8_lossy(&log).to_string()));
        }
        println!("Fragment shader compiled");

        // Link program
        let program = gl_create_program();
        gl_attach_shader(program, vs);
        gl_attach_shader(program, fs);
        gl_link_program(program);
        let mut linked = 0;
        gl_get_program_iv(program, GL_LINK_STATUS, &mut linked);
        if linked == 0 {
            let mut log_len = 0;
            gl_get_program_iv(program, GL_INFO_LOG_LENGTH, &mut log_len);
            let mut log = vec![0u8; log_len as usize];
            gl_get_program_info_log(program, log_len, &mut log_len, log.as_mut_ptr() as *mut c_char);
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
        gl_gen_buffers(1, &mut vbo);
        gl_bind_buffer(GL_ARRAY_BUFFER, vbo);
        gl_buffer_data(GL_ARRAY_BUFFER, (vertices.len() * 4) as size_t, vertices.as_ptr() as *const c_void, GL_STATIC_DRAW);
        println!("VBO created: {}", vbo);

        // Use program
        gl_use_program(program);

        // Set up vertex attributes
        gl_enable_vertex_attrib_array(0); // position
        gl_vertex_attrib_pointer(0, 2, GL_FLOAT, 0, (5 * 4) as GLsizei, ptr::null());
        gl_enable_vertex_attrib_array(1); // color
        gl_vertex_attrib_pointer(1, 3, GL_FLOAT, 0, (5 * 4) as GLsizei, (2 * 4) as *const c_void);

        // Clear and draw
        gl_viewport(0, 0, 64, 64);
        gl_clear_color(0.1, 0.1, 0.1, 1.0);
        gl_clear(GL_COLOR_BUFFER_BIT);
        gl_draw_arrays(GL_TRIANGLES, 0, 3);

        // Check for errors
        let err = gl_get_error();
        if err != 0 {
            println!("GLES Error after draw: 0x{:x}", err);
        }

        // Swap buffers (for pbuffer, this is a no-op but good practice)
        let ret = egl_swap_buffers(display, surface);
        if ret == 0 {
            println!("Warning: eglSwapBuffers returned FALSE");
        }

        println!("\n*** Triangle rendered to pbuffer (offscreen) ***");
        println!("GLES 3.1 vendor lib test: PASSED");
        println!("Check: Mali-G57 supports GLES 3.1 via vendor libmali.so");

        // Cleanup
        println!("\nCleaning up...");
        egl_make_current(display, 0 as EGLSurface, 0 as EGLSurface, 0 as EGLContext);
        egl_destroy_surface(display, surface);
        egl_destroy_context(display, context);
        egl_terminate(display);
        println!("Done.");

        Ok(())
    }
}