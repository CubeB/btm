	.globaltype __stack_pointer, i32
	.globl btm_get_sp
	.type btm_get_sp,@function
btm_get_sp:
	.functype btm_get_sp () -> (i32)
	global.get __stack_pointer
	end_function
	.globl btm_set_sp
	.type btm_set_sp,@function
btm_set_sp:
	.functype btm_set_sp (i32) -> ()
	local.get 0
	global.set __stack_pointer
	end_function
