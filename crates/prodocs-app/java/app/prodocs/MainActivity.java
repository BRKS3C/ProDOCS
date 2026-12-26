package app.prodocs;

import android.app.NativeActivity;
import android.content.Intent;

/**
 * La única clase Java propia, excepción a «Todo en Rust» aprobada (PLANS.md): lo que devuelve el
 * selector de archivos solo llega sobrescribiendo onActivityResult, y lo que dice el instalador de
 * una versión nueva, onNewIntent. Todo lo demás está en Rust.
 */
public final class MainActivity extends NativeActivity {
    /** El aviso del instalador; Rust lo recoge al volver a primer plano. */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
    }

    /**
     * Deja el archivo elegido en el intent, con la acción que dice si es para abrirlo (1) o para
     * guardar una copia (2); Rust lo recoge al volver a primer plano.
     */
    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (result == RESULT_OK && data != null) {
            setIntent(data.setAction(
                    request == 2 ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT));
        }
    }
}
