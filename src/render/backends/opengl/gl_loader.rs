#![allow(unsafe_op_in_unsafe_fn)]
#![allow(non_snake_case)]

use std::ffi::CString;
use windows::core::PCSTR;
use windows::Win32::Graphics::OpenGL::wglGetProcAddress;

// Типы функций OpenGL 3.3 Core
pub type PFNGLCREATESHADERPROC = unsafe extern "system" fn(u32) -> u32;
pub type PFNGLSHADERSOURCEPROC = unsafe extern "system" fn(u32, i32, *const *const i8, *const i32);
pub type PFNGLCOMPILESHADERPROC = unsafe extern "system" fn(u32);
pub type PFNGLGETSHADERIVPROC = unsafe extern "system" fn(u32, u32, *mut i32);
pub type PFNGLGETSHADERINFOLOGPROC = unsafe extern "system" fn(u32, i32, *mut i32, *mut i8);
pub type PFNGLCREATEPROGRAMPROC = unsafe extern "system" fn() -> u32;
pub type PFNGLATTACHSHADERPROC = unsafe extern "system" fn(u32, u32);
pub type PFNGLLINKPROGRAMPROC = unsafe extern "system" fn(u32);
pub type PFNGLGETPROGRAMIVPROC = unsafe extern "system" fn(u32, u32, *mut i32);
pub type PFNGLGETPROGRAMINFOLOGPROC = unsafe extern "system" fn(u32, i32, *mut i32, *mut i8);
pub type PFNGLUSEPROGRAMPROC = unsafe extern "system" fn(u32);
pub type PFNGLDELETESHADERPROC = unsafe extern "system" fn(u32);
pub type PFNGLDELETEPROGRAMPROC = unsafe extern "system" fn(u32);
pub type PFNGLGETUNIFORMLOCATIONPROC = unsafe extern "system" fn(u32, *const i8) -> i32;
pub type PFNGLUNIFORMMATRIX4FVPROC = unsafe extern "system" fn(i32, i32, u8, *const f32);
pub type PFNGLUNIFORM1IPROC = unsafe extern "system" fn(i32, i32);
pub type PFNGLGENVERTEXARRAYSPROC = unsafe extern "system" fn(i32, *mut u32);
pub type PFNGLBINDVERTEXARRAYPROC = unsafe extern "system" fn(u32);
pub type PFNGLDELETEVERTEXARRAYSPROC = unsafe extern "system" fn(i32, *const u32);
pub type PFNGLGENBUFFERSPROC = unsafe extern "system" fn(i32, *mut u32);
pub type PFNGLBINDBUFFERPROC = unsafe extern "system" fn(u32, u32);
pub type PFNGLBUFFERDATAPROC = unsafe extern "system" fn(u32, isize, *const core::ffi::c_void, u32);
pub type PFNGLBUFFERSUBDATAPROC = unsafe extern "system" fn(u32, isize, isize, *const core::ffi::c_void);
pub type PFNGLDELETEBUFFERSPROC = unsafe extern "system" fn(i32, *const u32);
pub type PFNGLENABLEVERTEXATTRIBARRAYPROC = unsafe extern "system" fn(u32);
pub type PFNGLVERTEXATTRIBPOINTERPROC = unsafe extern "system" fn(u32, i32, u32, u8, i32, *const core::ffi::c_void);
pub type PFNGLACTIVETEXTUREPROC = unsafe extern "system" fn(u32);
pub type PFNWGLSWAPINTERVALEXTPROC = unsafe extern "system" fn(i32) -> i32;

// OpenGL константы
pub const GL_FRAGMENT_SHADER: u32 = 0x8B30;
pub const GL_VERTEX_SHADER: u32 = 0x8B31;
pub const GL_COMPILE_STATUS: u32 = 0x8B81;
pub const GL_LINK_STATUS: u32 = 0x8B82;
pub const GL_ARRAY_BUFFER: u32 = 0x8892;
pub const GL_ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const GL_STATIC_DRAW: u32 = 0x88E4;
pub const GL_DYNAMIC_DRAW: u32 = 0x88E8;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_UNSIGNED_INT: u32 = 0x1405;
pub const GL_TRIANGLES: u32 = 0x0004;
pub const GL_TEXTURE0: u32 = 0x84C0;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_SRC_ALPHA: u32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const GL_SCISSOR_TEST: u32 = 0x0C11;

pub struct GlFunctions {
    pub glCreateShader: PFNGLCREATESHADERPROC,
    pub glShaderSource: PFNGLSHADERSOURCEPROC,
    pub glCompileShader: PFNGLCOMPILESHADERPROC,
    pub glGetShaderiv: PFNGLGETSHADERIVPROC,
    pub glGetShaderInfoLog: PFNGLGETSHADERINFOLOGPROC,
    pub glCreateProgram: PFNGLCREATEPROGRAMPROC,
    pub glAttachShader: PFNGLATTACHSHADERPROC,
    pub glLinkProgram: PFNGLLINKPROGRAMPROC,
    pub glGetProgramiv: PFNGLGETPROGRAMIVPROC,
    pub glGetProgramInfoLog: PFNGLGETPROGRAMINFOLOGPROC,
    pub glUseProgram: PFNGLUSEPROGRAMPROC,
    pub glDeleteShader: PFNGLDELETESHADERPROC,
    pub glDeleteProgram: PFNGLDELETEPROGRAMPROC,
    pub glGetUniformLocation: PFNGLGETUNIFORMLOCATIONPROC,
    pub glUniformMatrix4fv: PFNGLUNIFORMMATRIX4FVPROC,
    pub glUniform1i: PFNGLUNIFORM1IPROC,
    pub glGenVertexArrays: PFNGLGENVERTEXARRAYSPROC,
    pub glBindVertexArray: PFNGLBINDVERTEXARRAYPROC,
    pub glDeleteVertexArrays: PFNGLDELETEVERTEXARRAYSPROC,
    pub glGenBuffers: PFNGLGENBUFFERSPROC,
    pub glBindBuffer: PFNGLBINDBUFFERPROC,
    pub glBufferData: PFNGLBUFFERDATAPROC,
    pub glBufferSubData: PFNGLBUFFERSUBDATAPROC,
    pub glDeleteBuffers: PFNGLDELETEBUFFERSPROC,
    pub glEnableVertexAttribArray: PFNGLENABLEVERTEXATTRIBARRAYPROC,
    pub glVertexAttribPointer: PFNGLVERTEXATTRIBPOINTERPROC,
    pub glActiveTexture: PFNGLACTIVETEXTUREPROC,
    pub wglSwapIntervalEXT: Option<PFNWGLSWAPINTERVALEXTPROC>,
}

unsafe fn load_proc<T>(name: &str) -> Result<T, String> {
    let cname = CString::new(name).map_err(|e| e.to_string())?;
    let ptr = wglGetProcAddress(PCSTR(cname.as_ptr() as *const u8));
    if let Some(p) = ptr {
        Ok(std::mem::transmute_copy(&p))
    } else {
        Err(format!("OpenGL symbol '{}' not found via wglGetProcAddress", name))
    }
}

impl GlFunctions {
    pub unsafe fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let gl = Self {
            glCreateShader: load_proc("glCreateShader")?,
            glShaderSource: load_proc("glShaderSource")?,
            glCompileShader: load_proc("glCompileShader")?,
            glGetShaderiv: load_proc("glGetShaderiv")?,
            glGetShaderInfoLog: load_proc("glGetShaderInfoLog")?,
            glCreateProgram: load_proc("glCreateProgram")?,
            glAttachShader: load_proc("glAttachShader")?,
            glLinkProgram: load_proc("glLinkProgram")?,
            glGetProgramiv: load_proc("glGetProgramiv")?,
            glGetProgramInfoLog: load_proc("glGetProgramInfoLog")?,
            glUseProgram: load_proc("glUseProgram")?,
            glDeleteShader: load_proc("glDeleteShader")?,
            glDeleteProgram: load_proc("glDeleteProgram")?,
            glGetUniformLocation: load_proc("glGetUniformLocation")?,
            glUniformMatrix4fv: load_proc("glUniformMatrix4fv")?,
            glUniform1i: load_proc("glUniform1i")?,
            glGenVertexArrays: load_proc("glGenVertexArrays")?,
            glBindVertexArray: load_proc("glBindVertexArray")?,
            glDeleteVertexArrays: load_proc("glDeleteVertexArrays")?,
            glGenBuffers: load_proc("glGenBuffers")?,
            glBindBuffer: load_proc("glBindBuffer")?,
            glBufferData: load_proc("glBufferData")?,
            glBufferSubData: load_proc("glBufferSubData")?,
            glDeleteBuffers: load_proc("glDeleteBuffers")?,
            glEnableVertexAttribArray: load_proc("glEnableVertexAttribArray")?,
            glVertexAttribPointer: load_proc("glVertexAttribPointer")?,
            glActiveTexture: load_proc("glActiveTexture")?,
            wglSwapIntervalEXT: load_proc("wglSwapIntervalEXT").ok(),
        };
        Ok(gl)
    }
}
