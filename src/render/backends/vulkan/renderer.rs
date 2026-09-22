#![allow(unsafe_op_in_unsafe_fn)]

use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::backends::vulkan::shaders::{
    VulkanPushConstants, GLSL_SHADER_FRAG_SPV, GLSL_SHADER_VERT_SPV,
};
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use crate::render::gpu::{GpuFontAtlasData, GpuMesh, GpuVertex};
use ash::khr::{surface, swapchain, win32_surface};
use ash::vk;
use std::ffi::CStr;
use std::mem::size_of;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

pub struct Win32VulkanRenderer {
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    pub surface_loader: surface::Instance,
    pub surface: vk::SurfaceKHR,
    pub pdevice: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub queue_family_index: u32,
    pub swapchain_loader: swapchain::Device,
    pub swapchain: vk::SwapchainKHR,
    pub swapchain_images: Vec<vk::Image>,
    pub swapchain_image_views: Vec<vk::ImageView>,
    pub framebuffers: Vec<vk::Framebuffer>,
    pub render_pass: vk::RenderPass,
    pub overlay_render_pass: vk::RenderPass,
    pub descriptor_set_layout: vk::DescriptorSetLayout,
    pub pipeline_layout: vk::PipelineLayout,
    pub pipeline: vk::Pipeline,
    pub descriptor_pool: vk::DescriptorPool,
    pub descriptor_set: vk::DescriptorSet,
    pub font_sampler: vk::Sampler,
    pub font_image: vk::Image,
    pub font_memory: vk::DeviceMemory,
    pub font_image_view: vk::ImageView,
    pub command_pool: vk::CommandPool,
    pub command_buffers: Vec<vk::CommandBuffer>,
    pub vertex_buffer: Option<vk::Buffer>,
    pub vertex_memory: Option<vk::DeviceMemory>,
    pub vertex_capacity: usize,
    pub index_buffer: Option<vk::Buffer>,
    pub index_memory: Option<vk::DeviceMemory>,
    pub index_capacity: usize,
    pub image_available_semaphore: vk::Semaphore,
    pub render_finished_semaphore: vk::Semaphore,
    pub in_flight_fence: vk::Fence,
    pub mesh: GpuMesh,
    pub font_atlas: GpuFontAtlasData,
    pub vsync_enabled: bool,
    pub width: u32,
    pub height: u32,
    clip_stack: Vec<[f32; 4]>,
}

impl Win32VulkanRenderer {
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let entry = ash::Entry::load().map_err(|e| format!("Failed to load Vulkan library: {}", e))?;

        // 1. Instance с расширениями Surface и Win32Surface
        let app_name = CStr::from_bytes_with_nul(b"LuminateVulkanApp\0")?;
        let engine_name = CStr::from_bytes_with_nul(b"Luminate\0")?;

        let app_info = vk::ApplicationInfo::default()
            .application_name(app_name)
            .application_version(vk::make_api_version(0, 1, 0, 0))
            .engine_name(engine_name)
            .engine_version(vk::make_api_version(0, 1, 0, 0))
            .api_version(vk::API_VERSION_1_0);

        let extension_names = [
            surface::NAME.as_ptr(),
            win32_surface::NAME.as_ptr(),
        ];

        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_extension_names(&extension_names);

        let instance = entry.create_instance(&create_info, None)?;

        // 2. Поверхность окна Windows (HWND)
        let win32_surface_loader = win32_surface::Instance::new(&entry, &instance);
        let surface_loader = surface::Instance::new(&entry, &instance);

        let hinstance = GetModuleHandleW(windows::core::PCWSTR::null())?;
        let win32_create_info = vk::Win32SurfaceCreateInfoKHR::default()
            .hinstance(hinstance.0 as isize)
            .hwnd(hwnd.0 as isize);

        let surface = win32_surface_loader.create_win32_surface(&win32_create_info, None)?;

        // 3. Выбор физического устройства GPU
        let pdevices = instance.enumerate_physical_devices()?;
        let (pdevice, q_index) = pdevices
            .iter()
            .find_map(|&pd| {
                let props = instance.get_physical_device_queue_family_properties(pd);
                for (idx, q) in props.iter().enumerate() {
                    let has_graphics = q.queue_flags.contains(vk::QueueFlags::GRAPHICS);
                    let has_present = surface_loader.get_physical_device_surface_support(pd, idx as u32, surface).unwrap_or(false);
                    if has_graphics && has_present {
                        return Some((pd, idx as u32));
                    }
                }
                None
            })
            .ok_or_else(|| "No suitable Vulkan GPU device with graphics and surface support found")?;

        // 4. Логическое устройство
        let priorities = [1.0f32];
        let queue_info = vk::DeviceQueueCreateInfo::default()
            .queue_family_index(q_index)
            .queue_priorities(&priorities);

        let device_extensions = [swapchain::NAME.as_ptr()];
        let device_create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(std::slice::from_ref(&queue_info))
            .enabled_extension_names(&device_extensions);

        let device = instance.create_device(pdevice, &device_create_info, None)?;
        let queue = device.get_device_queue(q_index, 0);

        // 5. Swapchain
        let swapchain_loader = swapchain::Device::new(&instance, &device);
        let surface_caps = surface_loader.get_physical_device_surface_capabilities(pdevice, surface)?;

        let mut image_count = surface_caps.min_image_count + 1;
        if surface_caps.max_image_count > 0 && image_count > surface_caps.max_image_count {
            image_count = surface_caps.max_image_count;
        }

        let swap_extent = vk::Extent2D {
            width: width.max(1),
            height: height.max(1),
        };

        let swapchain_create_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(image_count)
            .image_format(vk::Format::B8G8R8A8_UNORM)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_extent(swap_extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(surface_caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);

        let swapchain = swapchain_loader.create_swapchain(&swapchain_create_info, None)?;
        let swapchain_images = swapchain_loader.get_swapchain_images(swapchain)?;

        // Image Views
        let mut swapchain_image_views = Vec::with_capacity(swapchain_images.len());
        for &img in &swapchain_images {
            let iv_info = vk::ImageViewCreateInfo::default()
                .image(img)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(vk::Format::B8G8R8A8_UNORM)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1),
                );
            let iv = device.create_image_view(&iv_info, None)?;
            swapchain_image_views.push(iv);
        }

        // 6. Render Pass
        let color_attachment = vk::AttachmentDescription::default()
            .format(vk::Format::B8G8R8A8_UNORM)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::PRESENT_SRC_KHR);

        let color_ref = [vk::AttachmentReference {
            attachment: 0,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        }];

        let subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&color_ref);

        let dependency = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags::empty())
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);

        let rp_info = vk::RenderPassCreateInfo::default()
            .attachments(std::slice::from_ref(&color_attachment))
            .subpasses(std::slice::from_ref(&subpass))
            .dependencies(std::slice::from_ref(&dependency));

        let render_pass = device.create_render_pass(&rp_info, None)?;

        // 6b. Overlay Render Pass (AttachmentLoadOp::LOAD для рисования поверх кадра игры)
        let overlay_attachment = vk::AttachmentDescription::default()
            .format(vk::Format::B8G8R8A8_UNORM)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::PRESENT_SRC_KHR)
            .final_layout(vk::ImageLayout::PRESENT_SRC_KHR);

        let overlay_rp_info = vk::RenderPassCreateInfo::default()
            .attachments(std::slice::from_ref(&overlay_attachment))
            .subpasses(std::slice::from_ref(&subpass))
            .dependencies(std::slice::from_ref(&dependency));

        let overlay_render_pass = device.create_render_pass(&overlay_rp_info, None)?;

        // 7. Framebuffers
        let mut framebuffers = Vec::with_capacity(swapchain_image_views.len());
        for &view in &swapchain_image_views {
            let fb_attachments = [view];
            let fb_info = vk::FramebufferCreateInfo::default()
                .render_pass(render_pass)
                .attachments(&fb_attachments)
                .width(swap_extent.width)
                .height(swap_extent.height)
                .layers(1);
            let fb = device.create_framebuffer(&fb_info, None)?;
            framebuffers.push(fb);
        }

        // 8. Descriptor Set Layout и Pipeline Layout
        let dsl_binding = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)];

        let dsl_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&dsl_binding);
        let descriptor_set_layout = device.create_descriptor_set_layout(&dsl_info, None)?;

        let push_constant_range = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .offset(0)
            .size(size_of::<VulkanPushConstants>() as u32)];

        let playout_info = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(std::slice::from_ref(&descriptor_set_layout))
            .push_constant_ranges(&push_constant_range);
        let pipeline_layout = device.create_pipeline_layout(&playout_info, None)?;

        // 9. Шейдерные модули
        let vs_info = vk::ShaderModuleCreateInfo::default().code(GLSL_SHADER_VERT_SPV);
        let fs_info = vk::ShaderModuleCreateInfo::default().code(GLSL_SHADER_FRAG_SPV);
        let vs_module = device.create_shader_module(&vs_info, None)?;
        let fs_module = device.create_shader_module(&fs_info, None)?;

        let main_entry = CStr::from_bytes_with_nul(b"main\0")?;
        let shader_stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vs_module)
                .name(main_entry),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fs_module)
                .name(main_entry),
        ];

        // 10. Графический конвейер (Pipeline)
        let binding_desc = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(size_of::<GpuVertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX)];

        let attr_descs = [
            vk::VertexInputAttributeDescription::default()
                .location(0)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(8),
            vk::VertexInputAttributeDescription::default()
                .location(2)
                .binding(0)
                .format(vk::Format::R8G8B8A8_UNORM)
                .offset(16),
        ];

        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&binding_desc)
            .vertex_attribute_descriptions(&attr_descs);

        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);

        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);

        let rasterizer = vk::PipelineRasterizationStateCreateInfo::default()
            .cull_mode(vk::CullModeFlags::NONE)
            .polygon_mode(vk::PolygonMode::FILL)
            .line_width(1.0);

        let multisampling = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);

        let color_blend_attachment = [vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA)];

        let color_blending = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(&color_blend_attachment);

        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic_state = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&dynamic_states);

        let pipeline_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&shader_stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport_state)
            .rasterization_state(&rasterizer)
            .multisample_state(&multisampling)
            .color_blend_state(&color_blending)
            .dynamic_state(&dynamic_state)
            .layout(pipeline_layout)
            .render_pass(render_pass)
            .subpass(0);

        let pipeline = device.create_graphics_pipelines(vk::PipelineCache::null(), std::slice::from_ref(&pipeline_info), None)
            .map_err(|e| format!("Failed to create graphics pipeline: {:?}", e.1))?[0];

        device.destroy_shader_module(vs_module, None);
        device.destroy_shader_module(fs_module, None);

        // 11. Descriptor Pool и Descriptor Set для текстуры шрифта
        let pool_size = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&pool_size);
        let descriptor_pool = device.create_descriptor_pool(&pool_info, None)?;

        let set_layouts = [descriptor_set_layout];
        let alloc_info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(descriptor_pool)
            .set_layouts(&set_layouts);
        let descriptor_set = device.allocate_descriptor_sets(&alloc_info)?[0];

        // 12. Шрифтовой атлас
        let font_bytes = assets
            .load("assets/fonts/Inter-Regular.ttf")
            .or_else(|| assets.load("fonts/Inter-Regular.ttf"))
            .unwrap_or_else(|| {
                std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
                    .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"))
                    .unwrap_or_default()
            });

        let mut font_atlas = GpuFontAtlasData::new(&font_bytes, 24.0)?;
        if let Some(logo_bytes) = assets.load("assets/logo.png").or_else(|| assets.load("logo.png")) {
            font_atlas.pack_image("assets/logo.png", &logo_bytes);
        }

        let font_img_info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .extent(vk::Extent3D { width: font_atlas.width, height: font_atlas.height, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let font_image = device.create_image(&font_img_info, None)?;
        let mem_reqs = device.get_image_memory_requirements(font_image);

        let mem_props = instance.get_physical_device_memory_properties(pdevice);
        let mem_type_idx = mem_props.memory_types[..mem_props.memory_type_count as usize]
            .iter()
            .enumerate()
            .position(|(idx, m)| (mem_reqs.memory_type_bits & (1 << idx)) != 0 && m.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
            .unwrap_or(0) as u32;

        let alloc_info = vk::MemoryAllocateInfo::default()
            .allocation_size(mem_reqs.size)
            .memory_type_index(mem_type_idx);
        let font_memory = device.allocate_memory(&alloc_info, None)?;
        device.bind_image_memory(font_image, font_memory, 0)?;

        let font_iv_info = vk::ImageViewCreateInfo::default()
            .image(font_image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
            );
        let font_image_view = device.create_image_view(&font_iv_info, None)?;

        let sampler_info = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR)
            .min_filter(vk::Filter::LINEAR)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE);
        let font_sampler = device.create_sampler(&sampler_info, None)?;

        let image_info = [vk::DescriptorImageInfo::default()
            .sampler(font_sampler)
            .image_view(font_image_view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];

        let write_set = [vk::WriteDescriptorSet::default()
            .dst_set(descriptor_set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .image_info(&image_info)];
        device.update_descriptor_sets(&write_set, &[]);

        // 13. Command Pool
        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(q_index)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let command_pool = device.create_command_pool(&pool_info, None)?;

        let cmd_alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(swapchain_images.len() as u32);
        let command_buffers = device.allocate_command_buffers(&cmd_alloc_info)?;

        // Загрузка пикселей шрифтового атласа в GPU память Vulkan через Staging Buffer
        let upload_size = (font_atlas.width * font_atlas.height * 4) as u64;
        let buf_info = vk::BufferCreateInfo::default()
            .size(upload_size)
            .usage(vk::BufferUsageFlags::TRANSFER_SRC)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let upload_buffer = device.create_buffer(&buf_info, None)?;
        let upload_reqs = device.get_buffer_memory_requirements(upload_buffer);
        let upload_mem_type = mem_props.memory_types[..mem_props.memory_type_count as usize]
            .iter()
            .enumerate()
            .position(|(idx, m)| (upload_reqs.memory_type_bits & (1 << idx)) != 0 && m.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT))
            .unwrap_or(0) as u32;
        let upload_alloc = vk::MemoryAllocateInfo::default()
            .allocation_size(upload_reqs.size)
            .memory_type_index(upload_mem_type);
        let upload_memory = device.allocate_memory(&upload_alloc, None)?;
        device.bind_buffer_memory(upload_buffer, upload_memory, 0)?;

        let ptr = device.map_memory(upload_memory, 0, upload_size, vk::MemoryMapFlags::empty())?;
        std::ptr::copy_nonoverlapping(font_atlas.pixels.as_ptr(), ptr as *mut u8, upload_size as usize);
        device.unmap_memory(upload_memory);

        // Переводим font_image: UNDEFINED -> TRANSFER_DST -> копируем -> SHADER_READ_ONLY_OPTIMAL
        let upload_cmd = command_buffers[0];
        let begin_info = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        device.begin_command_buffer(upload_cmd, &begin_info)?;

        let copy_barrier = [vk::ImageMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::empty())
            .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(font_image)
            .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1))];

        device.cmd_pipeline_barrier(
            upload_cmd,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &copy_barrier,
        );

        let copy_region = [vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
            .image_extent(vk::Extent3D { width: font_atlas.width, height: font_atlas.height, depth: 1 })];

        device.cmd_copy_buffer_to_image(upload_cmd, upload_buffer, font_image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &copy_region);

        let read_barrier = [vk::ImageMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ)
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(font_image)
            .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1))];

        device.cmd_pipeline_barrier(
            upload_cmd,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &read_barrier,
        );

        device.end_command_buffer(upload_cmd)?;

        let submit_info = [vk::SubmitInfo::default().command_buffers(std::slice::from_ref(&upload_cmd))];
        device.queue_submit(queue, &submit_info, vk::Fence::null())?;
        device.queue_wait_idle(queue)?;

        device.destroy_buffer(upload_buffer, None);
        device.free_memory(upload_memory, None);

        // 14. Синхронизация (Семафоры и Fence)
        let sem_info = vk::SemaphoreCreateInfo::default();
        let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
        let image_available_semaphore = device.create_semaphore(&sem_info, None)?;
        let render_finished_semaphore = device.create_semaphore(&sem_info, None)?;
        let in_flight_fence = device.create_fence(&fence_info, None)?;

        Ok(Self {
            entry,
            instance,
            surface_loader,
            surface,
            pdevice,
            device,
            queue,
            queue_family_index: q_index,
            swapchain_loader,
            swapchain,
            swapchain_images,
            swapchain_image_views,
            framebuffers,
            render_pass,
            overlay_render_pass,
            descriptor_set_layout,
            pipeline_layout,
            pipeline,
            descriptor_pool,
            descriptor_set,
            font_sampler,
            font_image,
            font_memory,
            font_image_view,
            command_pool,
            command_buffers,
            vertex_buffer: None,
            vertex_memory: None,
            vertex_capacity: 0,
            index_buffer: None,
            index_memory: None,
            index_capacity: 0,
            image_available_semaphore,
            render_finished_semaphore,
            in_flight_fence,
            mesh: GpuMesh::new(),
            font_atlas,
            vsync_enabled: true,
            width,
            height,
            clip_stack: Vec::new(),
        })
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        self.vsync_enabled = enabled;
    }

    pub unsafe fn resize(&mut self, width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h {
            return Ok(());
        }

        self.device.device_wait_idle()?;

        for &fb in &self.framebuffers {
            self.device.destroy_framebuffer(fb, None);
        }
        self.framebuffers.clear();

        for &iv in &self.swapchain_image_views {
            self.device.destroy_image_view(iv, None);
        }
        self.swapchain_image_views.clear();

        let surface_caps = self.surface_loader.get_physical_device_surface_capabilities(self.pdevice, self.surface)?;
        let swap_extent = vk::Extent2D { width: w, height: h };

        let mut image_count = surface_caps.min_image_count + 1;
        if surface_caps.max_image_count > 0 && image_count > surface_caps.max_image_count {
            image_count = surface_caps.max_image_count;
        }

        let swapchain_create_info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(image_count)
            .image_format(vk::Format::B8G8R8A8_UNORM)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_extent(swap_extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(surface_caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(if self.vsync_enabled { vk::PresentModeKHR::FIFO } else { vk::PresentModeKHR::IMMEDIATE })
            .old_swapchain(self.swapchain)
            .clipped(true);

        let new_swapchain = self.swapchain_loader.create_swapchain(&swapchain_create_info, None)?;
        self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        self.swapchain = new_swapchain;

        self.swapchain_images = self.swapchain_loader.get_swapchain_images(self.swapchain)?;

        for &img in &self.swapchain_images {
            let iv_info = vk::ImageViewCreateInfo::default()
                .image(img)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(vk::Format::B8G8R8A8_UNORM)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1),
                );
            let iv = self.device.create_image_view(&iv_info, None)?;
            self.swapchain_image_views.push(iv);
        }

        for &view in &self.swapchain_image_views {
            let fb_attachments = [view];
            let fb_info = vk::FramebufferCreateInfo::default()
                .render_pass(self.render_pass)
                .attachments(&fb_attachments)
                .width(w)
                .height(h)
                .layers(1);
            let fb = self.device.create_framebuffer(&fb_info, None)?;
            self.framebuffers.push(fb);
        }

        self.width = w;
        self.height = h;
        Ok(())
    }

    pub fn compile_draw_list_to_mesh(&mut self, draw_list: &DrawList) {
        self.mesh.clear();
        self.clip_stack.clear();

        for cmd in &draw_list.commands {
            match cmd {
                DrawCmd::PushClipRect(rect) => {
                    let clip = [rect.x, rect.y, rect.width, rect.height];
                    self.clip_stack.push(clip);
                    self.mesh.set_clip_rect(clip);
                }
                DrawCmd::PopClipRect => {
                    self.clip_stack.pop();
                    let clip = self.clip_stack.last().copied().unwrap_or([0.0, 0.0, 65535.0, 65535.0]);
                    self.mesh.set_clip_rect(clip);
                }
                DrawCmd::Rect { rect, radius, fill, border, border_width } => {
                    if let Some(bg) = fill {
                        if *radius > 1.0 {
                            self.mesh.add_rect_rounded_filled(rect, *radius, bg);
                        } else {
                            self.mesh.add_rect_filled(rect, bg);
                        }
                    }
                    if let Some(bc) = border {
                        self.mesh.add_rect_border(rect, *border_width, bc);
                    }
                }
                DrawCmd::Line { p1, p2, color, thickness } => {
                    self.mesh.add_line(p1, p2, *thickness, color);
                }
                DrawCmd::Circle { center, radius, fill, .. } => {
                    if let Some(c) = fill {
                        self.mesh.add_circle_filled(center, *radius, c);
                    }
                }
                DrawCmd::Text { text, rect, font_size, color, center, .. } => {
                    let scale = *font_size / self.font_atlas.font_size;
                    let (measured_w, measured_h) = self.font_atlas.measure_text(text, *font_size);

                    let start_x = if *center {
                        rect.x + (rect.width - measured_w) * 0.5
                    } else {
                        rect.x
                    };
                    let start_y = rect.y + (rect.height - measured_h) * 0.5;

                    let mut cur_x = start_x;
                    for c in text.chars() {
                        if let Some(glyph) = self.font_atlas.get_glyph(c) {
                            if glyph.width > 0.0 && glyph.height > 0.0 {
                                let gx = cur_x + glyph.offset_x * scale;
                                let gy = start_y + glyph.offset_y * scale;
                                let gw = glyph.width * scale;
                                let gh = glyph.height * scale;

                                let char_rect = DrawRect::new(gx, gy, gw, gh);
                                self.mesh.add_rect_textured(&char_rect, glyph.uv, color, 1);
                            }
                            cur_x += glyph.advance_width * scale;
                        } else {
                            cur_x += self.font_atlas.font_size * 0.5 * scale;
                        }
                    }
                }
                DrawCmd::Image { src, rect, tint, .. } => {
                    let uv = self.font_atlas.get_image_uv(src).unwrap_or([0.0, 0.0, 0.0, 0.0]);
                    let color = tint.clone().unwrap_or(Color::WHITE);
                    self.mesh.add_rect_textured(rect, uv, &color, 1);
                }
                _ => {}
            }
        }
    }

    pub unsafe fn render(
        &mut self,
        width: f32,
        height: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.device.wait_for_fences(&[self.in_flight_fence], true, u64::MAX)?;

        let (image_index, _) = match self.swapchain_loader.acquire_next_image(
            self.swapchain,
            u64::MAX,
            self.image_available_semaphore,
            vk::Fence::null(),
        ) {
            Ok(pair) => pair,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Ok(()),
            Err(e) => return Err(format!("AcquireNextImageKHR error: {:?}", e).into()),
        };

        self.device.reset_fences(&[self.in_flight_fence])?;

        let cmd = self.command_buffers[image_index as usize];
        let fb = self.framebuffers[image_index as usize];

        self.record_draw_commands(cmd, self.render_pass, fb, width, height, clear_color)?;

        // Отправка в очередь
        let wait_sems = [self.image_available_semaphore];
        let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
        let sig_sems = [self.render_finished_semaphore];
        let cmds = [cmd];

        let submit_info = [vk::SubmitInfo::default()
            .wait_semaphores(&wait_sems)
            .wait_dst_stage_mask(&wait_stages)
            .command_buffers(&cmds)
            .signal_semaphores(&sig_sems)];

        self.device.queue_submit(self.queue, &submit_info, self.in_flight_fence)?;

        // Present
        let swapchains = [self.swapchain];
        let image_indices = [image_index];
        let present_info = vk::PresentInfoKHR::default()
            .wait_semaphores(&sig_sems)
            .swapchains(&swapchains)
            .image_indices(&image_indices);

        let _ = self.swapchain_loader.queue_present(self.queue, &present_info);

        Ok(())
    }

    /// Отрисовка оверлея непосредственно перед вызовом `vkQueuePresentKHR`.
    ///
    /// Особенности:
    /// - Использует `overlay_render_pass` с `AttachmentLoadOp::LOAD` (сохраняет отрендеренный кадр игры под меню).
    /// - Записывает команды отрисовки меню в командный буфер.
    /// - Ожидает завершения семафоров кадра игры (`wait_semaphores`).
    /// - Сигнализирует `render_finished_semaphore`.
    /// - Возвращает семафор завершения оверлея, который хук должен подставить в `VkPresentInfoKHR::pWaitSemaphores`!
    /// - **НЕ** вызывает `queue_present`!
    pub unsafe fn render_to_queue_present(
        &mut self,
        image_index: u32,
        wait_semaphores: &[vk::Semaphore],
    ) -> Result<vk::Semaphore, Box<dyn std::error::Error>> {
        let idx = (image_index as usize).min(self.framebuffers.len().saturating_sub(1));

        let cmd = self.command_buffers[idx];
        let fb = self.framebuffers[idx];
        let w = self.width as f32;
        let h = self.height as f32;

        self.record_draw_commands(cmd, self.overlay_render_pass, fb, w, h, None)?;

        let wait_stages: Vec<vk::PipelineStageFlags> = (0..wait_semaphores.len())
            .map(|_| vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .collect();
        let sig_sems = [self.render_finished_semaphore];
        let cmds = [cmd];

        let submit_info = [vk::SubmitInfo::default()
            .wait_semaphores(wait_semaphores)
            .wait_dst_stage_mask(&wait_stages)
            .command_buffers(&cmds)
            .signal_semaphores(&sig_sems)];

        self.device.queue_submit(self.queue, &submit_info, vk::Fence::null())?;

        Ok(self.render_finished_semaphore)
    }

    /// Обновление изображений SwapChain и фреймбуферов при изменении разрешения окна игры (в хуке `vkCreateSwapchainKHR`)
    pub unsafe fn update_swapchain(
        &mut self,
        swapchain: vk::SwapchainKHR,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let _ = self.device.device_wait_idle();

        for &fb in &self.framebuffers {
            self.device.destroy_framebuffer(fb, None);
        }
        self.framebuffers.clear();

        for &iv in &self.swapchain_image_views {
            self.device.destroy_image_view(iv, None);
        }
        self.swapchain_image_views.clear();

        self.swapchain = swapchain;
        self.width = width.max(1);
        self.height = height.max(1);

        let swapchain_images = self.swapchain_loader.get_swapchain_images(swapchain)?;
        self.swapchain_images = swapchain_images;

        for &img in &self.swapchain_images {
            let iv_info = vk::ImageViewCreateInfo::default()
                .image(img)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(vk::Format::B8G8R8A8_UNORM)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1),
                );
            let iv = self.device.create_image_view(&iv_info, None)?;
            self.swapchain_image_views.push(iv);
        }

        for &view in &self.swapchain_image_views {
            let fb_attachments = [view];
            let fb_info = vk::FramebufferCreateInfo::default()
                .render_pass(self.render_pass)
                .attachments(&fb_attachments)
                .width(self.width)
                .height(self.height)
                .layers(1);
            let fb = self.device.create_framebuffer(&fb_info, None)?;
            self.framebuffers.push(fb);
        }

        Ok(())
    }

    /// Внутренняя запись команд отрисовки Luminate в CommandBuffer
    unsafe fn record_draw_commands(
        &mut self,
        cmd: vk::CommandBuffer,
        render_pass: vk::RenderPass,
        framebuffer: vk::Framebuffer,
        width: f32,
        height: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let device = &self.device;

        device.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;

        let begin_info = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        device.begin_command_buffer(cmd, &begin_info)?;

        let w = width.max(1.0);
        let h = height.max(1.0);

        let clear_val = match clear_color.as_ref() {
            Some(c) => [vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [c.r, c.g, c.b, c.a],
                },
            }],
            None => [vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.0, 0.0, 0.0, 0.0] },
            }],
        };

        let mut render_pass_begin_info = vk::RenderPassBeginInfo::default()
            .render_pass(render_pass)
            .framebuffer(framebuffer)
            .render_area(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D { width: w as u32, height: h as u32 },
            });

        if clear_color.is_some() {
            render_pass_begin_info = render_pass_begin_info.clear_values(&clear_val);
        }

        device.cmd_begin_render_pass(cmd, &render_pass_begin_info, vk::SubpassContents::INLINE);
        device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);

        let viewport = [vk::Viewport {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
            min_depth: 0.0,
            max_depth: 1.0,
        }];
        device.cmd_set_viewport(cmd, 0, &viewport);

        // Push constants (ортографическая проекция)
        let push_consts = VulkanPushConstants::new(w, h);
        let push_bytes = std::slice::from_raw_parts(
            &push_consts as *const _ as *const u8,
            size_of::<VulkanPushConstants>(),
        );
        device.cmd_push_constants(
            cmd,
            self.pipeline_layout,
            vk::ShaderStageFlags::VERTEX,
            0,
            push_bytes,
        );

        device.cmd_bind_descriptor_sets(
            cmd,
            vk::PipelineBindPoint::GRAPHICS,
            self.pipeline_layout,
            0,
            &[self.descriptor_set],
            &[],
        );

        let vtx_count = self.mesh.vertices.len();
        let idx_count = self.mesh.indices.len();

        if vtx_count > 0 && idx_count > 0 {
            // Динамический Vertex Buffer
            if self.vertex_buffer.is_none() || self.vertex_capacity < vtx_count {
                self.vertex_capacity = (vtx_count + 1024).next_power_of_two();
                let buf_size = (self.vertex_capacity * size_of::<GpuVertex>()) as u64;

                let buf_info = vk::BufferCreateInfo::default()
                    .size(buf_size)
                    .usage(vk::BufferUsageFlags::VERTEX_BUFFER)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE);
                let vb = device.create_buffer(&buf_info, None)?;
                let reqs = device.get_buffer_memory_requirements(vb);

                let mem_props = self.instance.get_physical_device_memory_properties(self.pdevice);
                let mem_type_idx = mem_props.memory_types[..mem_props.memory_type_count as usize]
                    .iter()
                    .enumerate()
                    .position(|(idx, m)| (reqs.memory_type_bits & (1 << idx)) != 0 && m.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT))
                    .unwrap_or(0) as u32;

                let alloc_info = vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(mem_type_idx);
                let mem = device.allocate_memory(&alloc_info, None)?;
                device.bind_buffer_memory(vb, mem, 0)?;

                self.vertex_buffer = Some(vb);
                self.vertex_memory = Some(mem);
            }

            if let (Some(vb), Some(mem)) = (self.vertex_buffer, self.vertex_memory) {
                let bytes_len = (vtx_count * size_of::<GpuVertex>()) as u64;
                let data_ptr = device.map_memory(mem, 0, bytes_len, vk::MemoryMapFlags::empty())?;
                std::ptr::copy_nonoverlapping(self.mesh.vertices.as_ptr() as *const u8, data_ptr as *mut u8, bytes_len as usize);
                device.unmap_memory(mem);

                device.cmd_bind_vertex_buffers(cmd, 0, &[vb], &[0]);
            }

            // Динамический Index Buffer
            if self.index_buffer.is_none() || self.index_capacity < idx_count {
                self.index_capacity = (idx_count + 2048).next_power_of_two();
                let buf_size = (self.index_capacity * size_of::<u32>()) as u64;

                let buf_info = vk::BufferCreateInfo::default()
                    .size(buf_size)
                    .usage(vk::BufferUsageFlags::INDEX_BUFFER)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE);
                let ib = device.create_buffer(&buf_info, None)?;
                let reqs = device.get_buffer_memory_requirements(ib);

                let mem_props = self.instance.get_physical_device_memory_properties(self.pdevice);
                let mem_type_idx = mem_props.memory_types[..mem_props.memory_type_count as usize]
                    .iter()
                    .enumerate()
                    .position(|(idx, m)| (reqs.memory_type_bits & (1 << idx)) != 0 && m.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT))
                    .unwrap_or(0) as u32;

                let alloc_info = vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(mem_type_idx);
                let mem = device.allocate_memory(&alloc_info, None)?;
                device.bind_buffer_memory(ib, mem, 0)?;

                self.index_buffer = Some(ib);
                self.index_memory = Some(mem);
            }

            if let (Some(ib), Some(mem)) = (self.index_buffer, self.index_memory) {
                let bytes_len = (idx_count * size_of::<u32>()) as u64;
                let data_ptr = device.map_memory(mem, 0, bytes_len, vk::MemoryMapFlags::empty())?;
                std::ptr::copy_nonoverlapping(self.mesh.indices.as_ptr() as *const u8, data_ptr as *mut u8, bytes_len as usize);
                device.unmap_memory(mem);

                device.cmd_bind_index_buffer(cmd, ib, 0, vk::IndexType::UINT32);
            }

            // Отрисовка батчей
            for call in &self.mesh.draw_calls {
                if call.index_count == 0 {
                    continue;
                }

                let sx = call.clip_rect[0].max(0.0) as i32;
                let sy = call.clip_rect[1].max(0.0) as i32;
                let sw = call.clip_rect[2].min(w) as u32;
                let sh = call.clip_rect[3].min(h) as u32;

                if sw > 0 && sh > 0 {
                    let scissor = [vk::Rect2D {
                        offset: vk::Offset2D { x: sx, y: sy },
                        extent: vk::Extent2D { width: sw, height: sh },
                    }];
                    device.cmd_set_scissor(cmd, 0, &scissor);
                    device.cmd_draw_indexed(cmd, call.index_count, 1, call.index_offset, 0, 0);
                }
            }
        }

        device.cmd_end_render_pass(cmd);
        device.end_command_buffer(cmd)?;

        Ok(())
    }
}

impl Drop for Win32VulkanRenderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();

            self.device.destroy_semaphore(self.image_available_semaphore, None);
            self.device.destroy_semaphore(self.render_finished_semaphore, None);
            self.device.destroy_fence(self.in_flight_fence, None);

            if let Some(vb) = self.vertex_buffer { self.device.destroy_buffer(vb, None); }
            if let Some(vm) = self.vertex_memory { self.device.free_memory(vm, None); }
            if let Some(ib) = self.index_buffer { self.device.destroy_buffer(ib, None); }
            if let Some(im) = self.index_memory { self.device.free_memory(im, None); }

            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_descriptor_pool(self.descriptor_pool, None);
            self.device.destroy_sampler(self.font_sampler, None);
            self.device.destroy_image_view(self.font_image_view, None);
            self.device.destroy_image(self.font_image, None);
            self.device.free_memory(self.font_memory, None);

            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_descriptor_set_layout(self.descriptor_set_layout, None);

            for &fb in &self.framebuffers { self.device.destroy_framebuffer(fb, None); }
            self.device.destroy_render_pass(self.overlay_render_pass, None);
            self.device.destroy_render_pass(self.render_pass, None);
            for &iv in &self.swapchain_image_views { self.device.destroy_image_view(iv, None); }
            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
            self.surface_loader.destroy_surface(self.surface, None);

            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
