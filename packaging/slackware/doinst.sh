#!/bin/sh
# doinst.sh para o pacote mide (Slackware).
# Função padrão de tratamento de arquivos de configuração .new do Slackware.
config() {
    NEW="$1"
    OLD="$(dirname "$NEW")/$(basename "$NEW" .new)"
    # Se não existe o arquivo antigo, renomeia o .new para o nome final.
    if [ ! -r "$OLD" ]; then
        mv "$NEW" "$OLD"
    elif [ "$(cat "$OLD" | md5sum)" = "$(cat "$NEW" | md5sum)" ]; then
        # Conteúdo idêntico: descarta o .new.
        rm "$NEW"
    fi
    # Senão: deixa o .new no lugar para o administrador decidir.
}

# Trata o arquivo de PAM da tela de bloqueio (nunca sobrescreve config local).
config etc/pam.d/mide-lock.new

# Atualiza o banco de dados de aplicações (se o diretório existir).
if [ -x /usr/bin/update-desktop-database ]; then
    /usr/bin/update-desktop-database -q /usr/share/applications 2>/dev/null
fi

exit 0
