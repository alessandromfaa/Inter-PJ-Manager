-- Papel restrito para preparar cadastro e emitir recibos, sem permissões de Pix.
ALTER TYPE user_role ADD VALUE IF NOT EXISTS 'RECEIPT_EDITOR';
