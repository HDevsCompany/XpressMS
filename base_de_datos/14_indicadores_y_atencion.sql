-- 14_indicadores_y_atencion.sql
-- Lo que hace falta para MEDIR los indicadores del proyecto y para atender a quien pide hablar con una persona.
--   1) Valoración: la nota de 1 a 5 (ya existía) más su comentario opcional y la fecha en que se dio.
--   2) Intervención humana: cuándo pidió la persona hablar con alguien del equipo, cuándo se atendió y quién la atendió.
--   3) Resultado de la conversación: se agregan 'apartado' (apartó productos) y 'derivada' (pasó a una persona).
--      El abandono NO se guarda: se calcula (conversación sin resultado y sin actividad por más de 30 minutos).
--   4) Título de la conversación (para el historial del cliente: primeras palabras de lo que pidió, o el nombre que él le ponga).
-- Es seguro ejecutarlo más de una vez.
-- Ejecutar en el SQL Editor de Neon (después de 13_servicios_imagen_y_aviso.sql), seleccionando todo el script.

Alter table Agente.Conversaciones add column if not exists ConversacionesValoracionComentario varchar(300);
Alter table Agente.Conversaciones add column if not exists ConversacionesValoracionFecha timestamptz;
Alter table Agente.Conversaciones add column if not exists ConversacionesIntervencionFecha timestamptz;
Alter table Agente.Conversaciones add column if not exists ConversacionesIntervencionAtendida timestamptz;
Alter table Agente.Conversaciones add column if not exists ConversacionesIntervencionUsuario char(9);
Alter table Agente.Conversaciones add column if not exists ConversacionesTitulo varchar(60);

Alter table Agente.Conversaciones drop constraint if exists ConversacionesResultadoCK;
Alter table Agente.Conversaciones add constraint ConversacionesResultadoCK check (ConversacionesResultado in
	('registro', 'consulta', 'cita', 'apartado', 'derivada', 'abandono'));

Do $$
begin
	if not exists (select 1 from pg_constraint where conname = 'conversacionesintervencionusuariofk') then
		Alter table Agente.Conversaciones add constraint ConversacionesIntervencionUsuarioFK
			foreign key (ConversacionesIntervencionUsuario) references Acceso.Usuarios (UsuariosCodigo);
	end if;
end $$;

Create index if not exists ConversacionesFechaInicioIX on Agente.Conversaciones (ConversacionesFechaInicio);
Create index if not exists ConversacionesClienteIX on Agente.Conversaciones (ConversacionesCliente, ConversacionesFechaActividad);
Create index if not exists ConversacionesIntervencionIX on Agente.Conversaciones (ConversacionesIntervencionHumana, ConversacionesIntervencionAtendida);
