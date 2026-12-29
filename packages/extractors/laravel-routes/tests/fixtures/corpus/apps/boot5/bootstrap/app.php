<?php
return Application::configure()->withMiddleware(function ($m) { $m->append('x'); })->create();
