fn main() {
    // El mismo estilo en el PC y en Android, para que los tests vean lo que verá el usuario.
    let mut config = slint_build::CompilerConfiguration::new().with_style("material".into());
    // Los tests de la interfaz buscan los elementos por tipo y por su texto accesible.
    if std::env::var("PROFILE").is_ok_and(|profile| profile != "release") {
        config = config.with_debug_info(true);
    }
    slint_build::compile_with_config("ui/main.slint", config).expect("la interfaz no compila");
}
